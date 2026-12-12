//! The EGL display and GL context on the GPU, and the read-back of a dmabuf through them.

use std::ffi::c_void;
use std::os::fd::BorrowedFd;

use r_egl as egl;
use waycast_core::{DmabufLayout, GpuBackend, Position, Region};

use crate::{Error, attribs};

/// `EGL_EXT_platform_device`: a display on an EGL device (a GPU), no window system.
const PLATFORM_DEVICE_EXT: egl::Enum = 0x313F;
/// `EGL_MESA_platform_surfaceless`: a display on Mesa's default GPU, no window system.
const PLATFORM_SURFACELESS_MESA: egl::Enum = 0x31DD;

type QueryDevices = unsafe extern "system" fn(egl::Int, *mut *mut c_void, *mut egl::Int) -> u32;
type ImageTargetTexture2D = unsafe extern "system" fn(gl::types::GLenum, *const c_void);

fn egl_error(call: &'static str) -> impl Fn(egl::Error) -> Error {
    move |e| Error::Egl {
        call,
        error: e.to_string(),
    }
}

fn gl_check(call: &'static str) -> Result<(), Error> {
    #[allow(unsafe_code)]
    // SAFETY: the backend's context is current on this thread.
    let code = unsafe { gl::GetError() };
    if code == gl::NO_ERROR {
        Ok(())
    } else {
        Err(Error::Gl { call, code })
    }
}

/// Reads back dmabufs on the GPU through EGL and OpenGL ES 2. Its GL context is current on
/// the thread that made it, so it stays on that thread.
#[derive(Debug)]
pub struct EglBackend {
    display: egl::Display,
    context: egl::Context,
    target_texture: ImageTargetTexture2D,
}

impl EglBackend {
    /// Opens an EGL display on the first GPU (`EGL_EXT_platform_device`, else Mesa's
    /// surfaceless platform) with an OpenGL ES 2 context current on this thread.
    ///
    /// # Errors
    ///
    /// [`Error::NoDisplay`] without a GPU EGL display; [`Error::Missing`] when EGL lacks
    /// dmabuf import or a surfaceless context; [`Error::Egl`] when a call fails.
    pub fn new() -> Result<Self, Error> {
        let display = open_display()?;
        let api = &egl::API;
        api.initialize(display)
            .map_err(egl_error("eglInitialize"))?;
        let extensions = api
            .query_string(Some(display), egl::EXTENSIONS)
            .map_err(egl_error("eglQueryString"))?
            .to_string_lossy()
            .into_owned();
        for needed in [
            "EGL_EXT_image_dma_buf_import_modifiers",
            "EGL_KHR_surfaceless_context",
            "EGL_KHR_no_config_context",
        ] {
            if !extensions.split(' ').any(|e| e == needed) {
                let _ = api.terminate(display);
                return Err(Error::Missing(needed));
            }
        }
        api.bind_api(egl::OPENGL_ES_API)
            .map_err(egl_error("eglBindAPI"))?;
        #[allow(unsafe_code)]
        // SAFETY: `EGL_NO_CONFIG_KHR` is a null config, valid with EGL_KHR_no_config_context.
        let no_config = unsafe { egl::Config::from_ptr(std::ptr::null_mut()) };
        let context = api
            .create_context(
                display,
                no_config,
                None,
                &[egl::CONTEXT_CLIENT_VERSION, 2, egl::NONE],
            )
            .map_err(egl_error("eglCreateContext"))?;
        api.make_current(display, None, None, Some(context))
            .map_err(egl_error("eglMakeCurrent"))?;
        gl::load_with(|name| {
            api.get_proc_address(name)
                .map_or(std::ptr::null(), |f| f as *const c_void)
        });
        let Some(f) = api.get_proc_address("glEGLImageTargetTexture2DOES") else {
            let _ = api.destroy_context(display, context);
            let _ = api.terminate(display);
            return Err(Error::Missing("glEGLImageTargetTexture2DOES"));
        };
        #[allow(unsafe_code)]
        // SAFETY: `glEGLImageTargetTexture2DOES` (GL_OES_EGL_image) has the C signature
        // `void (GLenum target, GLeglImageOES image)`.
        let target_texture =
            unsafe { std::mem::transmute::<extern "system" fn(), ImageTargetTexture2D>(f) };
        Ok(Self {
            display,
            context,
            target_texture,
        })
    }
}

/// The first GPU's display: the device platform, else the surfaceless one.
fn open_display() -> Result<egl::Display, Error> {
    let api = &egl::API;
    if let Some(query) = api.get_proc_address("eglQueryDevicesEXT") {
        #[allow(unsafe_code)]
        // SAFETY: `eglQueryDevicesEXT` (EGL_EXT_device_enumeration) has the C signature
        // `EGLBoolean (EGLint max, EGLDeviceEXT *devices, EGLint *count)`.
        let query = unsafe { std::mem::transmute::<extern "system" fn(), QueryDevices>(query) };
        let mut devices = [std::ptr::null_mut(); 8];
        let mut count = 0;
        #[allow(unsafe_code)]
        // SAFETY: `devices` has room for the 8 devices asked for; `count` is written.
        let ok = unsafe { query(devices.len() as egl::Int, devices.as_mut_ptr(), &mut count) };
        if ok != 0 && count > 0 {
            #[allow(unsafe_code)]
            // SAFETY: the device came from `eglQueryDevicesEXT`; the list ends in `NONE`.
            let display = unsafe {
                api.get_platform_display(PLATFORM_DEVICE_EXT, devices[0], &[egl::ATTRIB_NONE])
            };
            if let Ok(display) = display {
                return Ok(display);
            }
        }
    }
    #[allow(unsafe_code)]
    // SAFETY: the surfaceless platform takes `EGL_DEFAULT_DISPLAY` (null); the list ends in
    // `NONE`.
    unsafe {
        api.get_platform_display(
            PLATFORM_SURFACELESS_MESA,
            std::ptr::null_mut(),
            &[egl::ATTRIB_NONE],
        )
    }
    .map_err(|e| Error::NoDisplay(e.to_string()))
}

impl Drop for EglBackend {
    fn drop(&mut self) {
        let api = &egl::API;
        let _ = api.make_current(self.display, None, None, None);
        let _ = api.destroy_context(self.display, self.context);
        let _ = api.terminate(self.display);
    }
}

/// GL objects deleted on drop.
struct GlObjects {
    texture: u32,
    framebuffer: u32,
}

impl Drop for GlObjects {
    fn drop(&mut self) {
        #[allow(unsafe_code)]
        // SAFETY: the names came from this context's `glGen*`; deleting 0 is a no-op.
        unsafe {
            gl::DeleteFramebuffers(1, &self.framebuffer);
            gl::DeleteTextures(1, &self.texture);
        }
    }
}

/// An `EGLImage` destroyed on drop.
struct Image {
    display: egl::Display,
    image: egl::Image,
}

impl Drop for Image {
    fn drop(&mut self) {
        let _ = egl::API.destroy_image(self.display, self.image);
    }
}

impl GpuBackend for EglBackend {
    type Error = Error;

    fn read_back(
        &mut self,
        layout: &DmabufLayout,
        fds: &[BorrowedFd<'_>],
        crop: Option<Region>,
        out: &mut Vec<u8>,
    ) -> Result<(), Error> {
        let crop = crop.unwrap_or(Region {
            position: Position::default(),
            size: layout.size,
        });
        let fits = crop.position.x >= 0
            && crop.position.y >= 0
            && crop.position.x as u32 + crop.size.width <= layout.size.width
            && crop.position.y as u32 + crop.size.height <= layout.size.height;
        if !fits {
            return Err(Error::Crop {
                width: layout.size.width,
                height: layout.size.height,
            });
        }
        let attribs = attribs::dmabuf(layout, fds)?;
        #[allow(unsafe_code)]
        // SAFETY: the display is initialized, the list ends in `ATTRIB_NONE` and the fds
        // outlive the call; dmabuf import takes no context and no client buffer.
        let image = unsafe {
            egl::API.create_image(
                self.display,
                egl::Context::from_ptr(egl::NO_CONTEXT),
                egl::LINUX_DMA_BUF_EXT as u32,
                egl::ClientBuffer::from_ptr(std::ptr::null_mut()),
                &attribs,
            )
        }
        .map_err(egl_error("eglCreateImage"))?;
        let image = Image {
            display: self.display,
            image,
        };
        let mut objects = GlObjects {
            texture: 0,
            framebuffer: 0,
        };
        let (width, height) = (crop.size.width as usize, crop.size.height as usize);
        out.clear();
        out.resize(width * height * 4, 0);
        #[allow(unsafe_code)]
        // SAFETY: the context is current on this thread (`EglBackend` stays on it); the
        // texture is bound before the image is attached to it; `out` holds `width * height`
        // RGBA pixels, packed (alignment 1).
        unsafe {
            gl::GenTextures(1, &mut objects.texture);
            gl::BindTexture(gl::TEXTURE_2D, objects.texture);
            (self.target_texture)(gl::TEXTURE_2D, image.image.as_ptr());
            gl_check("glEGLImageTargetTexture2DOES")?;
            gl::GenFramebuffers(1, &mut objects.framebuffer);
            gl::BindFramebuffer(gl::FRAMEBUFFER, objects.framebuffer);
            gl::FramebufferTexture2D(
                gl::FRAMEBUFFER,
                gl::COLOR_ATTACHMENT0,
                gl::TEXTURE_2D,
                objects.texture,
                0,
            );
            let status = gl::CheckFramebufferStatus(gl::FRAMEBUFFER);
            if status != gl::FRAMEBUFFER_COMPLETE {
                return Err(Error::Gl {
                    call: "glCheckFramebufferStatus",
                    code: status,
                });
            }
            gl::PixelStorei(gl::PACK_ALIGNMENT, 1);
            // A texture's row 0 is the buffer's first row: no flip.
            gl::ReadPixels(
                crop.position.x,
                crop.position.y,
                width as i32,
                height as i32,
                gl::RGBA,
                gl::UNSIGNED_BYTE,
                out.as_mut_ptr().cast(),
            );
            gl_check("glReadPixels")?;
            gl::BindFramebuffer(gl::FRAMEBUFFER, 0);
        }
        drop(objects);
        drop(image);
        Ok(())
    }
}
