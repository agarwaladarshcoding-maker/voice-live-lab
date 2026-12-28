//! Finding out how something is done: addresses for the different searches, the good results of a page, and reading the best two.
#![allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Kind { Web, Images, Forums, Ai, ChatGpt }
#[derive(Clone, Debug, PartialEq)] pub struct Hit { pub title: String, pub url: String }
pub fn url(_k: Kind, _q: &str) -> String { String::new() }
/// The real results among the links of a result page (name, address): no adverts, no Google pages, no downloads, each once, at most 8.
pub fn hits(_links: &[(String, String)]) -> Vec<Hit> { vec![] }
/// Reads the best two at the same time without opening them and returns the steps they give, with the site of each.
pub fn read(_hits: &[Hit], _want: &str) -> Result<String, String> { Err("not built yet".into()) }
