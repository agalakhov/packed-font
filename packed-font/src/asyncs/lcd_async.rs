use {
    core::borrow::BorrowMut,
    embedded_graphics::prelude::Size,
    embedded_hal::digital::OutputPin,
    lcd_async::{
        Display,
        interface::Interface,
        models::Model,
        raw_framebuf::{IntoRawBytes, RawFrameBuf},
    },
};

use super::buffered::{Framebuffer, FramebufferMemory, UnbufferedDisplay};

impl<T, DI, MODEL, RST> FramebufferMemory<Display<DI, MODEL, RST>> for T
where
    T: BorrowMut<[u8]>,
    DI: Interface<Word = u8>,
    MODEL: Model,
    RST: OutputPin,
    MODEL::ColorFormat: IntoRawBytes,
{
    fn new(&mut self, size: Size) -> impl Framebuffer<Display<DI, MODEL, RST>> {
        RawFrameBuf::new(self.borrow_mut(), size.width as usize, size.height as usize)
    }
    fn len(&self) -> usize {
        self.borrow().len()
    }
}

impl<DI, MODEL, RST> Framebuffer<Display<DI, MODEL, RST>>
    for RawFrameBuf<MODEL::ColorFormat, &'_ mut [u8]>
where
    DI: Interface<Word = u8>,
    MODEL: Model,
    RST: OutputPin,
    MODEL::ColorFormat: IntoRawBytes,
{
    fn as_words(&self) -> &[<Display<DI, MODEL, RST> as UnbufferedDisplay>::Word] {
        self.as_bytes()
    }
}

impl<DI, MODEL, RST> UnbufferedDisplay for Display<DI, MODEL, RST>
where
    DI: Interface<Word = u8>,
    MODEL: Model,
    RST: OutputPin,
{
    type Color = MODEL::ColorFormat;
    type Error = DI::Error;
    type Word = u8;

    fn show_raw_data(
        &mut self,
        x: u16,
        y: u16,
        width: u16,
        height: u16,
        pixel_data: &impl Framebuffer<Self>,
    ) -> impl Future<Output = Result<(), Self::Error>> {
        Display::<DI, MODEL, RST>::show_raw_data(self, x, y, width, height, pixel_data.as_words())
    }
}
