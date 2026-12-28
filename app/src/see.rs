//! Pictures of the screen, a window or one part of it, and the words in them, read on this Mac.
#![allow(dead_code)]
use crate::ffi::*;
/// Words in a picture and where they are on the screen (points, 0,0 is the top left corner of the main screen).
#[derive(Clone, Debug)] pub struct Line { pub text: String, pub frame: CGRect }
/// A picture in a private folder. The folder is removed when this is dropped.
pub struct Shot { pub file: String, pub area: CGRect }
/// what: "" or "window", "screen", or a part of the window: "top", "bottom right", "middle"...
pub fn shot(_what: &str) -> Result<Shot, String> { Err("not built yet".into()) }
pub fn read(_s: &Shot) -> Result<Vec<Line>, String> { Err("not built yet".into()) }
/// The one line that has these words; an error in plain words when there is none or more than one.
pub fn find<'a>(_lines: &'a [Line], _want: &str) -> Result<&'a Line, String> { Err("not built yet".into()) }
/// The lines as text for the model, in reading order, each with where it stands.
pub fn list(_lines: &[Line]) -> String { String::new() }
