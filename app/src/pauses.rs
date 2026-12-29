//! Finds the short pauses in speech from loudness alone. The room's own noise is the quietest moment of the last 3 s,
//! so a humming room is not taken for speech, and loud or soft microphones both work. In the first 3 s that quietest moment may be
//! the voice itself, when somebody talks at once; so until then no room counts as louder than 250. The built-in microphone is empty for 0.16 s at its start;
//! that is no quiet room, so in the first 0.5 s the measuring starts anew after a nearly empty piece and the three behind it, which only get louder.
use std::collections::VecDeque;
const PAUSE: u32 = 12; // 240 ms of quiet ends a piece (20 ms frames), gentler so long words aren't clipped
const START: u32 = 2; // a click is not speech
#[derive(Default)] pub struct Pauses { last: VecDeque<f32>, pub speaking: bool, quiet: u32, loud: u32, heard: u32, rise: u32,
    /// Long speech without a pause is cut too, in the short dip between two words, so that work starts while the user talks on. Whether the last end was such a cut.
    eager: bool, pub torn: bool, long: u32, voice: f32, dip: u32 }
#[derive(PartialEq, Debug)] pub enum Now { Same, Starts, Ends }
impl Pauses {
    pub fn eager() -> Pauses { Pauses { eager: true, ..Pauses::default() } }
    pub fn floor(&self) -> f32 { if self.last.len() < 7 { return 250.0 } (0..self.last.len() - 2).map(|i| (self.last[i] + self.last[i + 1] + self.last[i + 2]) / 3.0).fold(f32::MAX, f32::min).min(if self.last.len() < 150 { 250.0 } else { f32::MAX }) }
    pub fn hear(&mut self, rms: f32) -> Now {
        self.heard += 1; if self.heard <= 25 && rms < 30.0 { self.last.clear(); self.rise = 3 } else if self.rise > 0 { self.rise -= 1 } else { self.last.push_back(rms) } if self.last.len() > 150 { self.last.pop_front(); }
        let loud = rms > (self.floor() * 2.5).max(100.0); if loud { self.quiet = 0 } else { self.quiet += 1 }
        if !self.speaking { self.loud = if loud { self.loud + 1 } else { 0 }; if self.loud >= START { self.speaking = true; self.long = 0; self.dip = 0; if self.voice == 0.0 { self.voice = rms } return Now::Starts } }
        else if self.quiet >= PAUSE { self.speaking = false; self.torn = false; self.loud = 0; return Now::Ends }
        else if self.eager {
            self.long += 1; if rms < self.voice * 0.35 { self.dip += 1 } else { self.dip = 0; self.voice += (rms - self.voice) * 0.05 }
            // Wait at least 2.0 s and require an 80-120 ms quiet dip so plosives inside long words never slice them.
            if self.long >= 100 && self.dip >= match self.long { 0..=149 => 6, 150..=219 => 5, _ => 4 } { self.speaking = false; self.torn = true; self.loud = 0; return Now::Ends }
        }
        Now::Same
    }
    /// Nothing was clearly speech, but there was more than the room: soft words, or words without any gap to compare them with.
    pub fn maybe(&self) -> bool { let f = self.floor(); self.last.iter().filter(|v| **v > (f * 1.6).max(60.0)).count() >= 5 }
}
#[cfg(test)]
mod tests { use super::*;
    // Loudness only, measured with this Mac's microphone in a quiet room: nothing said, three phrases, two phrases.
    #[rustfmt::skip] const QUIET: [u16; 202] = [200,218,161,216,194,195,196,227,221,219,240,232,253,214,203,221,197,184,209,182,177,207,184,166,202,157,197,188,173,165,218,164,204,195,219,186,203,200,238,234,194,187,161,215,185,193,181,201,214,208,167,215,192,197,219,201,188,168,190,160,188,196,182,203,208,245,220,232,201,203,214,200,225,209,209,171,210,198,191,207,232,222,228,176,219,219,224,212,210,270,250,242,237,227,193,230,249,230,244,247,216,245,209,229,232,233,204,187,223,190,228,232,184,211,263,205,215,180,197,207,213,185,222,210,202,208,212,250,198,231,242,240,207,208,211,186,216,211,236,195,194,222,215,183,237,228,262,217,261,270,232,209,228,252,237,265,186,203,204,210,183,197,177,194,225,193,209,209,190,231,211,231,235,210,229,254,198,245,229,201,218,209,181,189,176,169,182,178,164,189,175,171,161,205,200,222,176,192,222,222,214,181];
    #[rustfmt::skip] const THREE: [u16; 349] = [226,206,208,292,189,197,207,220,202,203,205,223,175,232,178,193,219,218,243,209,206,188,207,198,220,198,224,212,179,259,193,208,191,215,189,205,217,211,218,172,160,180,175,148,161,163,172,180,185,189,182,210,195,194,178,162,1574,3364,3111,3415,3449,3501,3578,2107,864,532,341,1047,2604,2436,2629,2688,2539,1329,671,414,485,460,2242,2603,2418,2644,2630,2689,2549,2712,2584,2610,2710,2457,2606,2099,1297,844,779,1266,2016,2001,2281,2580,2515,2548,2430,2157,1817,1684,1757,1290,1260,1267,1170,876,501,377,249,241,196,201,201,233,256,233,220,148,193,243,282,285,224,197,227,281,1049,1561,2058,2220,2708,3034,2578,1447,719,342,282,409,2150,2798,2710,2200,2030,1881,1832,2098,2146,1974,1407,955,1087,2298,2297,2084,2036,1888,1472,835,546,348,259,455,1232,2031,2139,2097,2102,1992,1927,2202,2402,2358,2363,2595,3633,3971,2985,1987,2577,2090,1341,1010,687,474,564,2101,2330,2229,2192,1641,2269,1855,1678,1804,1131,953,1620,1775,2105,2258,2033,1574,963,660,415,275,276,233,243,249,2098,2251,1992,2189,1898,1683,1664,1433,1546,1399,1413,1219,974,684,322,251,202,210,180,219,224,256,232,190,242,244,164,202,183,239,163,188,215,252,1139,1476,1544,1474,1459,1538,1249,1528,1314,1015,685,568,540,694,621,1189,2964,2467,2362,2099,1994,2262,2575,2134,1558,1451,3027,3172,3013,2327,2300,1234,975,691,433,228,212,209,194,237,196,139,171,178,160,144,214,187,185,183,217,207,211,209,212,207,219,205,239,216,233,203,198,191,209,212,252,264,228,202,232,256,231,194,219,218,216,200,230,194,171,190,197,222,212,213,215,234,225,210,163,189,196,186,201,197,200,158,165];
    #[rustfmt::skip] const TWO: [u16; 284] = [209,216,203,212,214,206,177,204,160,199,172,183,208,226,182,258,252,252,223,223,207,215,217,220,170,185,163,208,179,207,204,192,185,216,200,195,205,278,206,166,195,164,210,218,161,224,215,207,194,232,195,205,943,1539,2909,2626,2527,2942,3253,2721,2484,3402,2994,2779,2913,2564,1105,359,299,352,1247,2674,2477,3083,2269,1194,2589,3035,2939,3501,3111,2612,1568,679,489,507,460,684,2422,2742,3090,3114,2310,1494,1198,1137,1554,2948,3013,2504,1909,2276,2257,2369,1881,1070,986,1764,2020,1678,2714,2552,2052,1989,1711,1360,1075,842,624,473,290,317,236,167,204,255,213,228,214,212,233,209,251,264,270,313,220,301,279,226,195,194,184,220,1548,2384,2549,2348,2579,2526,2120,2259,3066,2731,2587,2546,2004,2384,2264,2216,2544,2333,2633,2915,2242,1885,1171,763,541,1798,2410,1913,2007,2298,2546,2807,3407,2867,2714,2373,1363,1265,893,551,2548,2920,3233,2987,3206,2990,2820,1688,994,476,410,719,2317,2876,2562,2878,2824,2715,2398,2299,2176,2181,1949,1763,1379,1260,941,673,531,479,310,238,173,182,199,175,185,189,225,206,149,164,176,153,150,181,161,157,223,161,188,197,189,182,202,201,210,202,251,210,185,192,173,182,190,177,161,211,191,223,166,195,178,206,201,192,256,233,219,201,252,224,232,213,207,215,187,178,202,200,179,211,161,227,197,223,249,215,219,227];
    fn pieces(x: &[u16], gain: f32) -> usize { let mut p = Pauses::default(); x.iter().filter(|v| p.hear(**v as f32 * gain) == Now::Starts).count() }
    fn all(x: &[u16]) -> Pauses { let mut p = Pauses::default(); for v in x { p.hear(*v as f32); } p }
    #[test] fn long_speech_is_cut_between_words() {
        let word = |n: usize, gap: usize| [vec![2000u16; n], vec![300; gap]].concat(); let x: Vec<u16> = [vec![200; 20], word(20, 6).repeat(12)].concat();
        let ends = |eager: bool| { let mut p = Pauses { eager, ..Pauses::default() }; x.iter().enumerate().filter(|(_, v)| p.hear(**v as f32) == Now::Ends).map(|(i, _)| i).collect::<Vec<_>>() };
        assert!(ends(false).is_empty()); let e = ends(true); assert!(e.len() >= 2 && e[0] >= 120 && e[0] < 160, "{e:?}"); // the first cut comes after 2.0 s of speech, never inside a 40-80 ms plosive dip
        let short_dip: Vec<u16> = [vec![200; 20], word(20, 3).repeat(6)].concat();
        let mut pe = Pauses { eager: true, ..Pauses::default() }; assert!(short_dip.iter().all(|v| pe.hear(*v as f32) != Now::Ends)); // 60 ms dip never slices a word
        let mut p = Pauses { eager: true, ..Pauses::default() }; assert!([2000; 140].iter().all(|v| p.hear(*v as f32) != Now::Ends)); // never inside a word
    }
    #[test] fn words_said_at_once_count() {
        let x: Vec<u16> = [2000; 30].into_iter().chain([200; 20]).chain([2000; 30]).chain([200; 20]).collect(); assert_eq!(pieces(&x, 1.0), 2);
        assert_eq!((pieces(&THREE[56..], 1.0), pieces(&TWO[52..], 1.0)), (3, 2)); // talking from the first moment
        let mut p = Pauses::default(); assert!([2000; 100].iter().skip(2).all(|v| p.hear(*v as f32) != Now::Ends)); // never cut in the middle of a word
        assert!(all(&THREE[56..100]).maybe());
    }
    #[test] fn the_empty_start_of_the_built_in_microphone() {
        for ramp in [[300, 67, 9, 1, 0, 0, 0, 0, 10, 151], [1226, 420, 80, 9, 1, 0, 0, 0, 264, 200], [637, 184, 34, 4, 0, 0, 0, 0, 48, 200]] {
            let with = |x: &[u16]| ramp.into_iter().chain(x.iter().copied()).collect::<Vec<u16>>();
            assert_eq!((pieces(&with(&QUIET), 1.0), pieces(&with(&THREE), 1.0), pieces(&with(&TWO), 1.0), pieces(&with(&THREE[56..]), 1.0)), (0, 3, 2, 3)); assert!(!all(&with(&QUIET)).maybe());
        }
    }
    #[test] fn talking_right_after_a_nearly_empty_start() { let x: Vec<u16> = [17; 15].into_iter().chain(TWO[52..].iter().copied()).collect(); assert_eq!(pieces(&x, 1.0), 2) }
    #[test] fn a_quiet_room_is_nothing() { assert!(!all(&QUIET).maybe()); assert!(all(&TWO).maybe()) }
    #[test] fn finds_the_real_pauses() { for g in [0.25, 0.5, 1.0, 2.0] { assert_eq!((pieces(&QUIET, g), pieces(&THREE, g), pieces(&TWO, g)), (0, 3, 2), "loudness x{g}") } }
}
