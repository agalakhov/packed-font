use {
    az::SaturatingCast,
    core::{convert::Infallible, fmt::Debug},
    embedded_graphics::{
        prelude::*,
        primitives::Rectangle,
        text::{Alignment, Baseline, Text, renderer::TextRenderer},
    },
    unwrap_infallible::UnwrapInfallible,
};

use {
    super::{AsyncTextRenderer, CharColorizer},
    crate::{CharacterStyle, UnpackStyle},
};

/// Async display interface.
pub trait UnbufferedDisplay {
    type Color: PixelColor;
    type Error: Debug;
    type Word;
    fn show_raw_data(
        &mut self,
        x: u16,
        y: u16,
        width: u16,
        height: u16,
        pixel_data: &impl Framebuffer<Self>,
    ) -> impl Future<Output = Result<(), Self::Error>>;
}

/// A display with a small buffer for a single character.
pub struct BufferedDisplay<DISP, BUF> {
    framebuffer: BUF,
    display: DISP,
    size: Size,
}

/// Trait for framebuffer memory.
pub trait FramebufferMemory<DISP>
where
    DISP: UnbufferedDisplay + ?Sized,
{
    fn new(&mut self, size: Size) -> impl Framebuffer<DISP>;
    fn len(&self) -> usize;
}

pub trait Framebuffer<DISP>: DrawTarget<Color = DISP::Color, Error = Infallible>
where
    DISP: UnbufferedDisplay + ?Sized,
{
    fn as_words(&self) -> &[DISP::Word];
}

impl<DISP, BUF> BufferedDisplay<DISP, BUF> {
    pub fn new(display: DISP, size: Size, framebuffer: BUF) -> Self {
        Self {
            framebuffer,
            display,
            size,
        }
    }
}

impl<DISP, BUF> AsyncTextRenderer for BufferedDisplay<DISP, BUF>
where
    DISP: UnbufferedDisplay,
    BUF: FramebufferMemory<DISP>,
{
    type Color = DISP::Color;
    type Error = DISP::Error;

    fn window_rectangle(&self) -> Rectangle {
        Rectangle::new(Point::zero(), self.size)
    }

    async fn display_within_window<S>(
        &mut self,
        text: &mut Text<'_, CharacterStyle<'_, S>>,
        limits: Rectangle,
    ) -> Result<Rectangle, Self::Error>
    where
        S: UnpackStyle<Color = Self::Color> + CharColorizer,
    {
        let offset = if text.text_style.alignment != Alignment::Left {
            let width = text
                .character_style
                .measure_string(text.text, Point::zero(), text.text_style.baseline)
                .bounding_box
                .size
                .width;
            match text.text_style.alignment {
                Alignment::Center => width / 2,
                Alignment::Right => width,
                Alignment::Left => unreachable!(),
            }
            .saturating_cast()
        } else {
            0
        };
        let origin = Point::new(text.position.x - offset, text.position.y);
        let zero = text
            .character_style
            .apply_baseline(Point::zero(), Baseline::Top);
        let mut point = text
            .character_style
            .apply_baseline(origin, text.text_style.baseline);
        point.y -= zero.y; // unapply baseline
        for chr in text.text.chars() {
            let size = text.character_style.measure_character(chr);

            let intersection = Rectangle::new(point, size).intersection(&limits);
            let zx = intersection.top_left.x - point.x;
            let zy = intersection.top_left.y - point.y;
            let offset_zero = Point::new(zero.x - zx, zero.y - zy);

            let mut character_buffer = self.framebuffer.new(intersection.size);

            text.character_style
                .draw_character(chr, offset_zero, &mut character_buffer)
                .unwrap_infallible();

            if let (Ok(x), Ok(y)) = (
                intersection.top_left.x.try_into(),
                intersection.top_left.y.try_into(),
            ) {
                let w = intersection.size.width.saturating_cast();
                let h = intersection.size.height.saturating_cast();
                self.display
                    .show_raw_data(x, y, w, h, &character_buffer)
                    .await?;
            }

            point.x += size.width as i32;
            text.character_style.style.next_character();
        }

        let height = text.character_style.line_height();
        let size = Size::new((point.x - origin.x).saturating_cast(), height);
        Ok(Rectangle::new(Point::new(origin.x, point.y), size))
    }

    async fn fill_solid(&mut self, area: Rectangle, color: Self::Color) -> Result<(), Self::Error> {
        let buf_size = self.framebuffer.len();
        let max_pixels =
            buf_size / size_of::<<<Self::Color as PixelColor>::Raw as RawData>::Storage>();
        let max_width = max_pixels as u32 / area.size.height;
        let buf_size = area
            .size
            .component_min(Size::new(max_width, area.size.height));
        let mut buffer = self.framebuffer.new(buf_size);
        buffer.clear(color);

        let mut x = area.top_left.x.saturating_cast();
        let y = area.top_left.y.saturating_cast();
        let mut width: u16 = area.size.width.saturating_cast();
        while width > 0 {
            let w = width.min(buf_size.width.saturating_cast());
            self.display
                .show_raw_data(x, y, w, buf_size.height.saturating_cast(), &buffer)
                .await?;
            width -= w;
            x += w;
        }

        Ok(())
    }
}
