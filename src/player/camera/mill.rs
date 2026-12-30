use super::{gpu::Video, picture::Format};
use std::mem::ManuallyDrop;
use windows::{
    Win32::{
        Foundation::{E_FAIL, RECT},
        Graphics::{Direct3D11::*, Dxgi::Common::*},
    },
    core::Result,
};

pub type Size = super::Size;

pub struct Mill {
    from: Size,
    to: Size,
    list: ID3D11VideoProcessorEnumerator,
    vp: ID3D11VideoProcessor,
}

impl Mill {
    pub fn new(v: &Video, from: Size, to: Size) -> Result<Mill> {
        unsafe {
            let rate = DXGI_RATIONAL { Numerator: 30, Denominator: 1 };
            let d = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
                InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
                InputFrameRate: rate,
                InputWidth: from.0 as u32,
                InputHeight: from.1 as u32,
                OutputFrameRate: rate,
                OutputWidth: to.0 as u32,
                OutputHeight: to.1 as u32,
                Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
            };
            let list = v.dev.CreateVideoProcessorEnumerator(&d)?;
            let vp = v.dev.CreateVideoProcessor(&list, 0)?;
            v.ctx.VideoProcessorSetStreamAutoProcessingMode(&vp, 0, false);
            v.ctx.VideoProcessorSetStreamFrameFormat(&vp, 0, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE);
            v.ctx.VideoProcessorSetOutputColorSpace1(&vp, DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709);
            Ok(Mill { from, to, list, vp })
        }
    }

    pub fn fits(&self, from: Size, to: Size) -> bool {
        (self.from, self.to) == (from, to)
    }

    pub fn target(&self, v: &Video, tex: &ID3D11Texture2D) -> Result<ID3D11VideoProcessorOutputView> {
        let d = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC { ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D, ..Default::default() };
        let mut out = None;
        unsafe { v.dev.CreateVideoProcessorOutputView(tex, &self.list, &d, Some(&mut out))? };
        Ok(out.ok_or(E_FAIL)?)
    }

    pub fn grind(
        &self,
        v: &Video,
        (tex, slice): (&ID3D11Texture2D, u32),
        f: &Format,
        part: &RECT,
        out: &ID3D11VideoProcessorOutputView,
    ) -> Result<()> {
        unsafe {
            let mut d = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC { ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D, ..Default::default() };
            d.Anonymous.Texture2D = D3D11_TEX2D_VPIV { MipSlice: 0, ArraySlice: slice };
            let mut view = None;
            v.dev.CreateVideoProcessorInputView(tex, &self.list, &d, Some(&mut view))?;
            v.ctx.VideoProcessorSetStreamSourceRect(&self.vp, 0, true, Some(part));
            v.ctx.VideoProcessorSetStreamColorSpace1(&self.vp, 0, f.colour);
            let mut s =
                [D3D11_VIDEO_PROCESSOR_STREAM { Enable: true.into(), pInputSurface: ManuallyDrop::new(view), ..Default::default() }];
            let done = v.ctx.VideoProcessorBlt(&self.vp, out, 0, &s);
            ManuallyDrop::drop(&mut s[0].pInputSurface);
            done
        }
    }
}
