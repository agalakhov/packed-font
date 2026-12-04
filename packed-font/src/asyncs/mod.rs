//! Async interface.

#[cfg(feature = "buffered")]
pub mod buffered;
#[cfg(feature = "lcd-async")]
mod lcd_async;

use crate::{CharacterStyle, UnpackStyle};
use embedded_graphics::{
    prelude::*,
    primitives::Rectangle,
    text::{Alignment, Text},
};

/// Text style trait that is able to colorize individual characters.
pub trait CharColorizer {
    fn next_character(&mut self);
}

impl<C> CharColorizer for crate::twocolor::TwoColor<C> {
    fn next_character(&mut self) {}
}

/// Text rendering target for async displays.
pub trait AsyncTextRenderer {
    type Color: Copy;
    type Error;

    fn window_rectangle(&self) -> Rectangle {
        Rectangle::new(
            Point::new(i32::MIN, i32::MIN),
            Size::new(u32::MAX, u32::MAX),
        )
    }

    fn display<S>(
        &mut self,
        text: &mut Text<'_, CharacterStyle<'_, S>>,
    ) -> impl Future<Output = Result<Rectangle, Self::Error>>
    where
        S: UnpackStyle<Color = Self::Color> + CharColorizer,
    {
        async move {
            let limits = self.window_rectangle();
            self.display_within_window(text, limits).await
        }
    }

    fn display_within_window<S>(
        &mut self,
        text: &mut Text<'_, CharacterStyle<'_, S>>,
        window: Rectangle,
    ) -> impl Future<Output = Result<Rectangle, Self::Error>>
    where
        S: UnpackStyle<Color = Self::Color> + CharColorizer;

    fn fill_solid(
        &mut self,
        area: Rectangle,
        color: Self::Color,
    ) -> impl Future<Output = Result<(), Self::Error>>;

    fn fit_to_width<S>(
        &mut self,
        text: &mut Text<'_, CharacterStyle<'_, S>>,
        width: u32,
    ) -> impl Future<Output = Result<(), Self::Error>>
    where
        S: UnpackStyle<Color = Self::Color> + CharColorizer,
    {
        async move {
            let bg = text.character_style.style.background_color();
            let rect = self.display(text).await?;
            if let Some(bg) = bg
                && rect.size.width < width
            {
                let rest = width - rect.size.width;
                let (l, r) = match text.text_style.alignment {
                    Alignment::Left => (0, rest),
                    Alignment::Right => (rest, 0),
                    Alignment::Center => {
                        let r = rest / 2;
                        let l = rest - r;
                        (l, r)
                    }
                };

                if l > 0 {
                    let fill = Rectangle::new(
                        rect.top_left - Size::new(l, 0),
                        Size::new(l, rect.size.height),
                    );
                    self.fill_solid(fill, bg).await?;
                }

                if r > 0 {
                    let fill = Rectangle::new(
                        rect.top_left + Size::new(rect.size.width, 0),
                        Size::new(r, rect.size.height),
                    );
                    self.fill_solid(fill, bg).await?;
                }
            }
            Ok(())
        }
    }
}
