//! Shops and bookings, in plain code: prices, the account, what binds the user, what is in the way, and the notepad of the thing chosen.
//! Nothing here touches the Mac; it only reads what stands on a page.

/// Who is signed in, as the page itself says it.
#[derive(Clone, Debug, PartialEq, Default)] pub enum Account { /** The name on the page; empty when it only shows "Sign out". */ In(String), Out, #[default] Unknown }
impl Account { pub fn shown(&self) -> String { match self { Account::In(n) if n.is_empty() => "signed in, the page shows no name".into(), Account::In(n) => n.clone(), Account::Out => "nobody is signed in".into(), Account::Unknown => "not shown on this page".into() } } }

fn low(s: &str) -> String { s.to_lowercase().replace('’', "'") }
pub fn words(s: &str) -> Vec<String> { low(s).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect() }
fn has_words(label: &[String], phrase: &str) -> bool { let p: Vec<&str> = phrase.split(' ').collect(); label.windows(p.len()).any(|w| w.iter().zip(&p).all(|(a, b)| a == b)) }

const SIGN_IN: [&str; 7] = ["sign in", "signin", "log in", "login", "log on", "sign up", "register"];
const SIGN_OUT: [&str; 4] = ["sign out", "signout", "log out", "logout"];
/// The name after "Hello, ..." or "Signed in as ...". None when it is no greeting of a person.
fn greeted(label: &str) -> Option<String> {
    let l = label.trim(); let lo = low(l); let p = ["signed in as ", "logged in as ", "google account: ", "welcome back, ", "welcome, ", "hello, ", "hello ", "hi, ", "hi ", "namaste, ", "namaste "].iter().find(|p| lo.starts_with(**p))?;
    let rest: String = l.chars().skip(p.chars().count()).collect(); let name = rest.split([',', '|', '(', '\n', '!', '.']).next().unwrap_or("").trim(); let cut = ["account", "returns", "orders", "profile"]; let w: Vec<&str> = name.split_whitespace().take_while(|w| !cut.contains(&low(w).as_str())).collect();
    let no = ["there", "guest", "user", "everyone", "all", "world", "how", "what", "we", "can", "i", "sign", "log", "login", "signin", "to", "customer", "visitor", "again", "welcome", "need", "friend", "friends"]; if w.is_empty() || w.len() > 4 || w.iter().any(|x| no.contains(&low(x).as_str())) || !w[0].starts_with(char::is_alphabetic) { return None }
    Some(w.join(" "))
}
/// `items`: (role, label) in reading order. A greeting or "Sign out" means signed in; else a "Sign in" button means signed out.
pub fn account<'a>(items: impl Iterator<Item = (&'a str, &'a str)>) -> Account {
    let (mut out, mut inside) = (false, false);
    for (i, (role, label)) in items.enumerate() {
        let control = matches!(role, "link" | "button"); let short = label.chars().count() <= 70; if !short || !(control || role == "text" && i < 40) { continue }
        if let Some(n) = greeted(label) { return Account::In(n) }
        let w = words(label); if w.len() > 8 { continue }
        if control && SIGN_OUT.iter().any(|p| has_words(&w, p)) { inside = true }
        if (control && w.len() <= 6 || matches!(w.first().map(String::as_str), Some("hello" | "hi" | "welcome"))) && SIGN_IN[..5].iter().any(|p| has_words(&w, p)) { out = true }
    }
    if inside { Account::In(String::new()) } else if out { Account::Out } else { Account::Unknown }
}
/// Is this the page where one signs in? A password field, or a heading that says so.
pub fn sign_in_page<'a>(mut items: impl Iterator<Item = (&'a str, &'a str, &'a str)>) -> bool { items.any(|(role, label, value)| role == "field" && value == "(hidden)" || role == "heading" && { let w = words(label); w.len() <= 5 && SIGN_IN[..5].iter().any(|p| has_words(&w, p)) }) }
/// A button that signs in. The user does that, never the app.
pub fn signs_in(label: &str) -> bool { let w = words(label); w.len() <= 7 && (SIGN_IN.iter().any(|p| has_words(&w, p)) || has_words(&w, "continue with") || w.len() <= 2 && ["continue", "next", "verify", "submit"].iter().any(|p| has_words(&w, p))) }
/// "Continue with Google": signs in with one click, without a password.
pub fn one_click_sign_in(label: &str) -> bool { let w = words(label); w.len() <= 6 && ["google", "apple", "facebook", "microsoft", "truecaller", "passkey"].iter().any(|p| w.iter().any(|x| x == p)) && ["sign in", "log in", "login", "signin", "continue with", "sign up"].iter().any(|p| has_words(&w, p)) }
/// A field for a password, a code sent to the phone, or a card. "PIN code" is the postal code in India and is fine.
pub fn secret_field(label: &str, value: &str) -> bool {
    if value == "(hidden)" { return true } let w = words(label); let any = |l: &[&str]| l.iter().any(|p| has_words(&w, p));
    if any(&["pin code", "pincode", "postal code", "zip code", "coupon code", "promo code", "gift code"]) && !any(&["upi", "otp", "cvv"]) { return false }
    any(&["password", "passcode", "otp", "one time", "verification code", "security code", "auth code", "authentication code", "cvv", "cvc", "card number", "debit card", "credit card", "expiry", "upi pin", "atm pin", "enter pin", "mpin", "pin", "aadhaar", "aadhar", "6 digit code"])
}

// ---- what binds the user ----
const BINDING: [&str; 56] = ["place order", "place your order", "place my order", "place the order", "order now", "submit order", "confirm order", "confirm your order", "complete order", "complete purchase", "buy now", "buy it now", "buy with", "proceed to pay", "proceed to buy", "proceed to payment", "continue to payment", "continue to pay", "pay now", "make payment", "confirm payment", "confirm and pay", "swipe to pay", "slide to pay", "use this payment", "confirm purchase", "confirm booking", "confirm your booking", "confirm reservation", "complete booking", "complete reservation", "finish booking", "submit booking", "request to book", "book now", "book and pay", "book ticket", "book tickets", "book seat", "book seats", "book appointment", "make reservation", "reserve now", "reserve a", "reserve table", "reserve seat", "start free trial", "start trial", "start membership", "subscribe now", "renew now", "rent now", "place bid", "pre order", "preorder now", "add money"];
const LOCAL: [&str; 7] = ["अभी खरीदें", "ऑर्डर करें", "भुगतान", "बुक करें", "खरीदें", "ऑर्डर दें", "आरक्षित करें"];
const MONEY: [&str; 13] = ["reserve", "book", "booking", "reservation", "payment", "bid", "rent", "renew", "recharge", "upgrade", "preorder", "topup", "enrol"];
/// Does pressing this spend money or bind the user? `role` as in the screen list. Only ever adds to the older word list in hands.rs.
pub fn binds(role: &str, label: &str) -> bool {
    let w = words(label); if w.is_empty() || role == "field" { return false } if LOCAL.iter().any(|p| label.contains(p)) { return true }
    let control = !matches!(role, "row" | "text" | "heading" | "tab"); let starts = |n: usize| BINDING.iter().any(|p| (0..n.min(w.len())).any(|i| has_words(&w[i..w.len().min(i + p.split(' ').count())], p)));
    if !control { return w.len() <= 5 && starts(1) } // a plain text that is really a button; not a sentence that speaks of an order
    if BINDING.iter().any(|p| has_words(&w, p)) && (role != "link" || w.len() <= 8 || starts(1)) { return true }
    let looks = matches!(w[0].as_str(), "my" | "manage" | "view" | "see" | "track" | "print" | "how" | "why" | "about" | "download"); let short = role != "link" || w.len() <= 8;
    // Prices make labels long: "Pay ₹1,299.00 now with your HDFC card ending 1234".
    !looks && short && (w.iter().any(|x| MONEY.contains(&x.as_str())) || matches!(w[0].as_str(), "pay" | "buy" | "order" | "purchase" | "subscribe" | "donate"))
}
/// "Continue", "Confirm", "Submit": harmless on most pages, but it can be the last step where one pays.
pub fn vague(label: &str) -> bool { let w = words(label); !w.is_empty() && w.len() <= 4 && ["continue", "confirm", "submit", "proceed", "complete", "finish", "done", "agree", "accept", "ok", "okay", "yes", "go", "swipe", "next"].contains(&w[0].as_str()) && !w.iter().any(|x| matches!(x.as_str(), "all" | "cookie" | "cookies" | "shopping" | "browsing" | "website")) }
/// Is this a page where one pays or settles a booking?
pub fn checkout<'a>(url: &str, mut lines: impl Iterator<Item = &'a str>) -> bool {
    segments(url).iter().any(|s| ["checkout", "payment", "payments", "pay", "placeorder", "place-order", "buy", "review-order", "confirm"].contains(&s.as_str()))
        || lines.any(|l| { let w = words(l); w.len() <= 10 && ["order total", "amount payable", "total payable", "payable amount", "total amount", "grand total", "total to pay", "to pay", "payment method", "review your order", "review your booking"].iter().any(|p| has_words(&w, p)) })
}
fn segments(url: &str) -> Vec<String> { let u = low(url); u.split("://").nth(1).unwrap_or("").split(['?', '#']).next().unwrap_or("").split('/').skip(1).filter(|s| !s.is_empty()).map(|s| s.trim_end_matches(".html").to_string()).collect() }
/// An address that orders or pays just by being opened.
pub fn paying_address(url: &str) -> bool { segments(url).iter().any(|s| ["pay", "payment", "checkout", "buy", "order", "placeorder", "place-order", "place_order", "purchase", "confirm-order", "confirm-booking", "booked", "reserve"].contains(&s.as_str())) }
/// Puts something into the basket or keeps it for the user.
pub fn adds(label: &str) -> bool { let w = words(label); w.len() <= 8 && w.first().is_some_and(|f| f == "add" || f == "move" || f == "put") && w.iter().any(|x| matches!(x.as_str(), "basket" | "cart" | "bag" | "trolley")) }
/// Is this the basket, or does the page say that the thing is in it now?
pub fn in_basket(url: &str, lines: &[String]) -> bool { segments(url).iter().any(|s| s.split(['-', '_']).any(|w| ["basket", "cart", "bag", "checkout"].contains(&w))) || lines.iter().any(|l| { let w = words(l); w.len() <= 12 && ["added to", "is in your", "your basket", "your cart", "your bag", "shopping cart", "shopping bag"].iter().any(|p| has_words(&w, p)) && w.iter().any(|x| matches!(x.as_str(), "basket" | "cart" | "bag")) && !has_words(&w, "is empty") }) }
/// The button behind which a site shows who is signed in.
pub fn profile(role: &str, label: &str) -> bool { matches!(role, "link" | "button") && ["profile", "account", "my account", "my profile", "your account", "user account", "user profile", "account menu", "user menu", "profile menu"].contains(&words(label).join(" ").as_str()) }
/// Is this job about the user's own things, so that it matters who is signed in?
pub fn own_job(said: &str) -> bool { wants_all(said) || words(said).iter().any(|x| matches!(x.as_str(), "my" | "basket" | "cart" | "orders" | "bookings" | "tickets" | "wishlist")) }
/// Only the basket was asked for, so the way to the till is not taken.
pub fn only_basket(said: &str) -> bool { let w = words(said); !wants_all(said) && !w.iter().any(|x| matches!(x.as_str(), "checkout" | "pay")) && !has_words(&w, "check out") }
/// Did they ask for the basket in so many words? Then a button that buys at once is not a way to do it.
pub fn basket_wanted(said: &str) -> bool { only_basket(said) && words(said).iter().any(|x| matches!(x.as_str(), "basket" | "cart" | "bag" | "trolley")) }
/// Does the user want it bought or booked, not only put aside?
pub fn wants_all(said: &str) -> bool { let w = words(said); w.iter().any(|x| matches!(x.as_str(), "buy" | "book" | "order" | "reserve" | "purchase")) && !["don t", "do not", "stop before", "only put"].iter().any(|p| has_words(&w, p)) }
/// Steps that belong to one person: their basket, their orders, an order, a booking.
pub fn personal(role: &str, label: &str) -> bool { let w = words(label); adds(label) || binds(role, label) || w.len() <= 5 && w.iter().any(|x| x == "checkout") || w.len() <= 5 && w.first().is_some_and(|f| f == "add") && w.iter().any(|x| x == "wishlist") || w.len() <= 4 && w.iter().any(|x| matches!(x.as_str(), "my" | "your")) && w.iter().any(|x| matches!(x.as_str(), "orders" | "bookings" | "trips" | "basket" | "cart" | "bag" | "wishlist" | "tickets")) }

// ---- money and dates ----
/// Amounts with a currency, in hundredths, and how they are written: "₹1,29,999", "Rs. 499", "1200 rupees".
pub fn amounts(s: &str) -> Vec<(i64, String)> {
    let c: Vec<char> = s.chars().collect(); let (mut out, mut i) = (vec![], 0);
    while i < c.len() {
        if !c[i].is_ascii_digit() { i += 1; continue }
        let a = i; let mut e = i; while e < c.len() && (c[e].is_ascii_digit() || matches!(c[e], ',' | '.') && c.get(e + 1).is_some_and(|x| x.is_ascii_digit())) { e += 1 }
        let raw: String = c[a..e].iter().collect(); i = e; let before: String = low(&c[a.saturating_sub(5)..a].iter().collect::<String>()); let b = before.trim_end(); let after = low(&c[e..c.len().min(e + 8)].iter().collect::<String>()); let f = after.trim_start();
        let mark = ["₹", "$", "€", "£", "rs", "rs.", "inr", "eur", "usd"].iter().any(|m| b.ends_with(m)) || ["rupee", "euro", "dollar", "₹", "€", "inr", "/-"].iter().any(|m| f.starts_with(m)) || f.starts_with("rs") && !f[2..].starts_with(char::is_alphabetic);
        if !mark { continue } let plain = raw.replace(',', ""); let (whole, cents) = plain.split_once('.').unwrap_or((&plain, "")); let Ok(n) = whole.parse::<i64>() else { continue }; let cc: String = cents.chars().chain("00".chars()).take(2).collect();
        let shown = if ["₹", "$", "€", "£"].iter().any(|m| b.ends_with(m)) { format!("{}{raw}", b.chars().last().unwrap_or(' ')) } else if b.ends_with('.') || b.ends_with("rs") || b.ends_with("inr") { format!("₹{raw}") } else { format!("{raw} {}", f.split_whitespace().next().unwrap_or("")).trim().to_string() }; out.push((n.saturating_mul(100) + cc.parse::<i64>().unwrap_or(0), shown));
    }
    out
}
/// What has to be paid in the end, as the page writes it. The surest words win: "Order total" before "Total" before "Subtotal".
pub fn total(lines: &[String]) -> Option<(i64, String)> {
    for keys in [&["order total", "grand total", "amount payable", "total payable", "payable amount", "total amount", "total to pay", "you pay", "to pay", "final price", "total price"][..], &["total"][..], &["subtotal", "sub total"][..]] {
        for (i, l) in lines.iter().enumerate() {
            let w = words(l); if w.len() > 14 || !keys.iter().any(|k| has_words(&w, k)) || w.iter().any(|x| matches!(x.as_str(), "saving" | "savings" | "saved" | "discount" | "mrp" | "items" | "tax")) && amounts(l).is_empty() { continue }
            if let Some(a) = amounts(l).pop() { return Some(a) } if let Some(a) = lines.iter().skip(i + 1).take(2).find_map(|n| amounts(n).into_iter().next()) { return Some(a) }
        } }
    None
}
#[derive(Clone, Debug, PartialEq)] pub enum Price { Max(i64), Exactly(i64) }
fn number(w: &[&str]) -> Option<(i64, usize)> { let t = w.first()?.trim_start_matches(['₹', '$', '€', '£']).trim_end_matches(['.', ',', '?', '!']).replace(',', ""); let (d, k) = match t.strip_suffix('k') { Some(d) => (d.to_string(), 1000.0), None => (t, 1.0) }; let n: f64 = d.parse().ok()?; let (m, used) = match w.get(1).map(|x| x.trim_matches(',')) { Some("thousand") => (1000.0, 2), Some("lakh" | "lakhs") => (100000.0, 2), _ => (1.0, 1) }; Some(((n * k * m * 100.0).round() as i64, used)) }
/// The price the user named: "under 2000 rupees", "for ₹1199".
pub fn wish(said: &str) -> Option<Price> {
    let l = low(said).replace("rs. ", "₹").replace("rs ", "₹").replace("₹ ", "₹"); let w: Vec<&str> = l.split_whitespace().collect(); let mut last = None;
    for i in 0..w.len() {
        let two = format!("{} {}", w[i], w.get(i + 1).unwrap_or(&"")); let max = matches!(w[i], "under" | "below" | "within" | "maximum" | "max" | "upto") || ["less than", "up to", "at most", "more than", "budget of", "cheaper than", "not over"].contains(&two.as_str()); if w[i] == "more" && (i == 0 || !matches!(w[i - 1], "not" | "no")) { continue }
        let exact = matches!(w[i], "for" | "at" | "costs" | "costing"); if !max && !exact { continue }
        for j in i + 1..(i + 4).min(w.len()) { let Some((n, used)) = number(&w[j..]) else { continue }; let next = w.get(j + used).copied().unwrap_or("").trim_matches(|c: char| !c.is_alphanumeric()); let money = w[j].starts_with(['₹', '$', '€', '£']) || ["rupee", "rupees", "rs", "inr", "euro", "euros", "dollars", "bucks"].contains(&next);
            if money || max && n >= 10000 && !["km", "kg", "kilos", "minutes", "hours", "litre", "litres", "ml", "gb", "tb", "inch", "inches", "people", "calories", "grams", "steps", "watts", "mah", "words", "pages"].contains(&next) { last = Some(if max { Price::Max(n) } else { Price::Exactly(n) }) } break }
    }
    last
}
fn money(n: i64) -> String { let (r, c) = (n / 100, n % 100); let s = r.to_string(); let g = if s.len() > 3 { let (h, t) = s.split_at(s.len() - 3); let mut o = String::new(); for (i, ch) in h.chars().enumerate() { if i > 0 && (h.len() - i) % 2 == 0 { o.push(',') } o.push(ch) } format!("{o},{t}") } else { s }; if c == 0 { g } else { format!("{g}.{c:02}") } }
const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
/// Day and month of every date in a text: "5 January", "Jan 5th", "05/01/2027", "2027-01-05". Numbers are read the Indian way, day first.
pub fn dates(s: &str) -> Vec<(u32, u32)> {
    let w = words(s); let day = |x: &str| x.trim_end_matches(|c: char| c.is_alphabetic()).parse::<u32>().ok().filter(|d| (1..=31).contains(d) && x.len() <= 4); let mon = |x: &str| if x.len() < 3 || x.len() > 9 { None } else { MONTHS.iter().position(|m| x.starts_with(m)).filter(|m| ["january", "february", "march", "april", "may", "june", "july", "august", "september", "sept", "october", "november", "december"].iter().any(|f| f.starts_with(MONTHS[*m]) && (*f == x || x == MONTHS[*m]))).map(|m| m as u32 + 1) }; let mut out = vec![];
    for i in 0..w.len() { if let Some(m) = mon(&w[i]) { if let Some(d) = i.checked_sub(1).and_then(|k| day(&w[k])).or_else(|| w.get(i + 1).and_then(|x| day(x))) { out.push((d, m)) } } }
    for t in s.split(|c: char| c.is_whitespace() || c == ',') { let p: Vec<&str> = t.split(['/', '-', '.']).collect(); if p.len() == 3 { let n: Vec<u32> = p.iter().filter_map(|x| x.parse().ok()).collect(); if n.len() == 3 { let (d, m) = if n[0] > 31 { (n[2], n[1]) } else { (n[0], n[1]) }; if (1..=31).contains(&d) && (1..=12).contains(&m) { out.push((d, m)) } } } }
    out
}

// ---- pages that are not ready, and things in the way ----
/// Words that say the page is still at work: "Loading…", "Please wait".
pub fn loading(label: &str) -> bool { let l = low(label); let l = l.trim(); let n = l.split_whitespace().count(); let dots = l.ends_with('…') || l.ends_with("..."); let begins = |p: &[&str]| p.iter().any(|x| l.starts_with(x)); n <= 3 && begins(&["loading"]) || n <= 12 && begins(&["please wait", "hang on", "just a moment", "one moment", "hold on"]) || dots && n <= 10 && begins(&["loading", "searching", "fetching", "finding", "getting", "checking", "updating", "processing", "looking for", "preparing", "still loading"]) }
/// The safest button of a cookie box, app offer, newsletter or advert that lies over the page. `items`: (role, label).
pub fn in_the_way(items: &[(&str, &str)]) -> Option<(usize, &'static str)> {
    let says = |keys: &[&str]| items.iter().any(|(r, l)| matches!(*r, "text" | "heading") && { let w = words(l); keys.iter().any(|k| has_words(&w, k)) }); let button = |f: &dyn Fn(&str, &[String]) -> bool| items.iter().position(|(r, l)| matches!(*r, "button" | "link") && { let w = words(l); !w.is_empty() && w.len() <= 6 && f(&low(l), &w) });
    if says(&["cookie", "cookies", "your privacy", "consent"]) { if let Some(i) = button(&|_, w| (w.iter().any(|x| x == "necessary" || x == "essential") && !w.iter().any(|x| matches!(x.as_str(), "manage" | "about" | "what"))) || ["reject", "reject all", "reject cookies", "decline", "decline all", "refuse all", "deny", "deny all", "continue without accepting"].contains(&w.join(" ").as_str())) { return Some((i, "a cookie box")) } }
    if says(&["app", "our app"]) { if let Some(i) = button(&|_, w| ["continue on website", "continue on web", "continue in browser", "stay on website", "stay in browser", "use website", "continue without app", "not now", "no thanks", "maybe later"].contains(&w.join(" ").as_str())) { return Some((i, "an app offer")) } }
    if says(&["newsletter", "notifications", "subscribe", "exclusive offers", "sign up for"]) { if let Some(i) = button(&|_, w| ["not now", "no thanks", "maybe later", "no", "don t allow", "skip"].contains(&w.join(" ").as_str())) { return Some((i, "an offer")) } }
    button(&|_, w| ["close ad", "skip ad", "skip ads", "close advert", "close advertisement"].contains(&w.join(" ").as_str())).map(|i| (i, "an advert"))
}

// ---- the notepad of the thing chosen ----
/// Facts of the one thing the user wants, kept by the app and compared with the page.
#[derive(Default, Clone, Debug)]
pub struct Deal { pub item: String, pub price: String, pub size: String, pub date: String, pub delivery: String,
    /// Something was put into a basket or taken for a booking; whether the model was told about a difference; the question the user said yes to.
    pub taken: bool, pub told: bool, /** The job came to a step that belongs to one person. */ pub mine: bool, pub asked: String, /** Everything this job has put into the basket. */ pub basket: Vec<String>, pub pushed: bool, /** The model was sent once to find out who is signed in. */ pub who: bool,
    /// The site and its account; whether the user wants to go on without one; what the page was still doing when we stopped waiting; the last page that stayed nearly empty.
    pub account: (String, Account), /** Prices read from lists; the page they were last read from; how often the app went to look at a cheaper one. */ pub seen: Vec<Seen>, pub read: String, pub cheaper: u8, pub guest: bool, pub slow: String, pub thin: String, /** An address that never matches its page, so it is no sign of waiting. */ pub odd: String }
fn put(a: &mut String, v: &serde_json::Value) -> bool { match v.as_str().map(str::trim).filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("none") && !s.eq_ignore_ascii_case("unknown") && *a != **s) { Some(s) => { *a = s.chars().take(120).collect(); true } None => false } }
impl Deal {
    /// Takes over what the model writes down. True when something is new.
    pub fn note(&mut self, v: &serde_json::Value) -> bool { let was = self.item.clone(); let new = put(&mut self.item, &v["item"]); if new && !was.is_empty() && fits(&was, &self.item) <= 0.5 { (self.price, self.size, self.delivery) = Default::default() } let a = put(&mut self.price, &v["price"]); let b = put(&mut self.size, &v["size"]); let c = put(&mut self.date, &v["date"]); let d = put(&mut self.delivery, &v["delivery"]); new || a || b || c || d }
    pub fn line(&self) -> String { [("", &self.item), ("size ", &self.size), ("", &self.price), ("on ", &self.date), ("delivery ", &self.delivery)].iter().filter(|x| !x.1.is_empty() && !(x.0 == "size " && self.has_size())).map(|x| format!("{}{}", x.0, x.1)).collect::<Vec<_>>().join(", ") }
    /// Remembers the prices on a page. `items`: (label, greyed out). A page whose address or title is that of a known thing is its own page.
    pub fn remember(&mut self, said: &str, url: &str, title: &str, lines: &[String], links: &[(String, String)], items: &[(&str, bool)]) {
        let page = |u: &str| u.split(['?', '#']).next().unwrap_or("").split("/ref=").next().unwrap_or("").trim_end_matches('/').to_string(); let t = title.split(" - ").next().unwrap_or("");
        let size = wanted_size(said); let none = size.as_ref().is_some_and(|z| items.iter().any(|(l, off)| { let w = words(l); (*off || gone(l)) && w.first().is_some_and(|x| x == z || x == "size" && w.get(1) == Some(z)) }));
        let here: Vec<usize> = self.seen.iter().enumerate().filter(|(_, s)| s.url.contains("://") && page(&s.url) == page(url)).map(|x| x.0).collect(); /* some shops tell their things apart only after the "?" */
        let own = (here.len() == 1).then(|| here[0]).or_else(|| self.seen.iter().position(|s| same_thing(&s.name, t)));
        if let Some(i) = own { self.seen[i].opened = true; let top = find(&self.seen[i].name, lines).unwrap_or(0); if none || lines.iter().skip(top).take(12).any(|l| gone(l) && words(l).len() <= 4) { self.seen[i].out = true } }
        for c in cards(lines, links) { match self.seen.iter_mut().find(|s| s.name == c.name) { Some(s) => { s.price = c.price; s.shown = c.shown; s.out |= c.out } None => if self.seen.len() < 400 { self.seen.push(c) } } }
    }
    fn paid(&self) -> Option<i64> { amounts(&self.price).first().map(|a| a.0).or_else(|| self.seen.iter().find(|s| same_thing(&s.name, &self.item)).map(|s| s.price)) }
    /// A cheaper thing of the same kind that nobody has looked at yet. None when that cannot be told for sure.
    pub fn cheaper_one(&self, said: &str) -> Option<&Seen> { let k = kind(said, &self.item); let p = self.paid()?; if !cheapest(said) || k.is_empty() { return None } self.seen.iter().filter(|s| s.price < p && !s.opened && !s.out && same_kind(&k, &s.name) && !same_thing(&s.name, &self.item)).min_by_key(|s| s.price) }
    /// It really is the cheapest of the things read: of how many. None when that was not checked.
    pub fn is_cheapest(&self, said: &str) -> Option<usize> { let k = kind(said, &self.item); let p = self.paid()?; if k.is_empty() || !self.seen.iter().any(|s| same_thing(&s.name, &self.item)) { return None } let fit: Vec<&Seen> = self.seen.iter().filter(|s| same_kind(&k, &s.name)).collect(); (fit.len() > 1 && !fit.iter().any(|s| s.price < p && !s.out)).then_some(fit.len()) }
    /// Takes "it is the cheapest" out of the words for the user when that was not checked. Only for a thing that is being bought; answers to plain questions stay.
    pub fn honest(&self, said: &str, say: &str) -> String {
        if !cheapest(said) || !cheapest(say) || self.item.is_empty() && !self.taken || self.is_cheapest(said).is_some() { return say.to_string() }
        let kept: Vec<&str> = say.split_inclusive(". ").filter(|s| !cheapest(s)).collect(); let k = kept.concat().trim().to_string(); if k.is_empty() { UNCHECKED.into() } else { k }
    }
    fn has_size(&self) -> bool { has_words(&words(&self.item), &format!("size {}", self.size.to_lowercase())) }
    /// What on this page is not as the user asked or as it was noted. Empty when everything fits.
    pub fn wrong(&self, said: &str, lines: &[String]) -> Vec<String> {
        let mut bad = vec![]; if self.item.is_empty() { return bad }
        let Some(at) = find(&self.item, lines) else { bad.push(format!("“{}” is not on this page", self.item)); return bad };
        if !self.size.is_empty() { let s = words(&self.size); let s = s.strip_prefix(&["size".to_string()][..]).unwrap_or(&s).join(" "); if !s.is_empty() && !lines.iter().any(|l| has_words(&words(l), &s)) { bad.push(format!("size {} is not shown", self.size)) } }
        let near = price_at(at, lines); let noted = amounts(&self.price).into_iter().next().or_else(|| amounts(&format!("₹{}", self.price.trim())).into_iter().next());
        match (wish(said), &near) {
            (Some(Price::Exactly(p)), Some(n)) if n.0 != p => bad.push(format!("it costs {} here, not {} as you said", n.1, money(p))),
            (Some(Price::Max(p)), Some(n)) if n.0 > p => bad.push(format!("it costs {} here, more than your {}", n.1, money(p))),
            (_, Some(n)) if noted.as_ref().is_some_and(|x| x.0 != n.0 && total(lines).is_none_or(|t| t.0 != x.0)) => bad.push(format!("it costs {} here, it was {} before", n.1, noted.map(|x| x.1).unwrap_or_default())), _ => {} }
        // The date the user named must stand on the page, if the page shows dates at all.
        let all: Vec<(u32, u32)> = lines.iter().flat_map(|l| dates(l)).collect(); if let Some(d) = dates(said).last().or(dates(&self.date).last()) { if !all.is_empty() && !all.contains(d) { bad.push(format!("the page does not show {} {}", d.0, MONTHS[d.1 as usize - 1])) } }
        bad
    }
}
// ---- the cheapest ----
/// A thing with its price, as it stood on a list. `opened`: its own page was looked at. `out`: sold out, or not in the wanted size.
#[derive(Clone, Debug, PartialEq)] pub struct Seen { pub name: String, pub url: String, pub price: i64, pub shown: String, pub opened: bool, pub out: bool }
pub const UNCHECKED: &str = "I have not checked which one costs the least.";
pub fn cheapest(said: &str) -> bool { let w = words(said); w.iter().any(|x| x == "cheapest") || ["lowest price", "lowest priced", "least expensive", "least costly"].iter().any(|p| has_words(&w, p)) }
fn gone(line: &str) -> bool { let w = words(line); w.len() <= 8 && ["sold out", "out of stock", "currently unavailable", "not available"].iter().any(|p| has_words(&w, p)) }
/// The things on a list: a link with a name, and the first real price before the next link. What has no price of its own is left out, never guessed.
pub fn cards(lines: &[String], links: &[(String, String)]) -> Vec<Seen> {
    let link = |l: &str| links.iter().find(|x| x.0 == l && words(l).len() > 1); let mut out: Vec<Seen> = vec![];
    for (i, l) in lines.iter().enumerate() { let Some((name, url)) = link(l) else { continue }; let card: Vec<&String> = lines[i + 1..].iter().take(12).take_while(|n| link(n).is_none()).collect();
        let p = card.iter().find(|n| { let w = words(n); !amounts(n).is_empty() && !w.iter().any(|x| matches!(x.as_str(), "mrp" | "off" | "save" | "saving" | "emi" | "month" | "coupon" | "cashback" | "delivery" | "exchange" | "per" | "total" | "bank")) }).and_then(|n| amounts(n).into_iter().next());
        if let Some((price, shown)) = p { if !out.iter().any(|s| s.name == *name) { out.push(Seen { name: name.clone(), url: url.clone(), price, shown, opened: false, out: card.iter().any(|n| gone(n)) }) } } }
    out
}
/// The size the user named: "in size 9".
fn wanted_size(said: &str) -> Option<String> { let w = words(said); w.iter().rposition(|x| x == "size").and_then(|i| w.get(i + 1)).cloned() }
/// The words that say what kind of thing it is: those the user said that also stand in the name of the chosen one.
fn kind(said: &str, item: &str) -> Vec<String> { let one = |w: &str| w.strip_suffix('s').filter(|x| x.len() > 2).unwrap_or(w).to_string(); let s: Vec<String> = words(said).iter().map(|w| one(w)).collect(); words(item).iter().map(|w| one(w)).filter(|w| s.contains(w) && w.parse::<f64>().is_err() && !matches!(w.as_str(), "the" | "a" | "an" | "in" | "and" | "for" | "of" | "with" | "size" | "one" | "pair" | "set" | "to" | "my" | "me" | "on")).collect() }
fn same_kind(kind: &[String], name: &str) -> bool { let n = words(name); kind.iter().all(|k| n.iter().any(|w| w == k || w.strip_suffix('s') == Some(k))) }
fn same_thing(a: &str, b: &str) -> bool { fits(a, b) >= 0.99 && fits(b, a) >= 0.6 || fits(b, a) >= 0.99 && fits(a, b) >= 0.6 }

/// How many of the words of `item` stand in `line`, 0 to 1.
fn fits(item: &str, line: &str) -> f64 { let i: Vec<String> = words(item).into_iter().filter(|w| !matches!(w.as_str(), "the" | "a" | "in" | "and" | "with" | "for" | "of" | "size")).collect(); if i.is_empty() { return 0.0 } let l = words(line); i.iter().filter(|w| l.contains(w)).count() as f64 / i.len() as f64 }
/// The line that names the item: the one with most of its words, the first of equals.
pub fn find(item: &str, lines: &[String]) -> Option<usize> { let mut best = (0.0, 0); for (i, l) in lines.iter().enumerate() { if l.chars().count() > 300 { continue } let f = fits(item, l); if f > best.0 { best = (f, i) } } (best.0 >= 0.6).then_some(best.1) }
/// The price that belongs to the line of the item: in it, or in one of the next lines before a total.
pub fn price_at(at: usize, lines: &[String]) -> Option<(i64, String)> { lines.iter().skip(at).take(6).take_while(|l| !words(l).iter().any(|w| w.ends_with("total"))).find_map(|l| amounts(l).into_iter().next()) }
/// What this page wants before it shows the thing itself. A "Subscribe" somewhere on a page that also plays is no wall.
pub fn wall<'a>(items: impl Iterator<Item = (&'a str, &'a str, &'a str)>) -> Option<&'static str> {
    let l: Vec<(String, String)> = items.map(|(r, l, _)| (r.to_string(), format!(" {} ", l.to_lowercase().replace('’', "'")))).collect(); let any = |k: &[&str]| l.iter().any(|(_, t)| t.chars().count() < 400 && k.iter().any(|k| t.contains(k)));
    if any(&["not available in your country", "not available in your region", "not available in your location", "isn't available in your", "unavailable in your", "not available in your area"]) { return Some("another country") }
    if any(&["subscribe to watch", "to watch this, subscribe", "subscription to watch", "subscribe to continue", "subscribe to keep", "to continue watching", "to keep watching, ", "premium members only", "only for premium", "premium only", "members only", "join to watch", "upgrade to watch", "become a member to", "choose a plan", "choose your plan", "pick your plan", "select a plan", "pick a plan", "choose the plan", "subscribe to read", "subscribers only"]) { return Some("a subscription") }
    if any(&["sign in to watch", "log in to watch", "sign up to watch", "create an account to watch", "sign in to continue", "log in to continue", "sign in to play", "login to watch", "login to continue"]) { return Some("a sign-in") }
    let plays = l.iter().any(|(r, t)| r == "button" && [" play", " pause", " watch now", " watch episode"].iter().any(|p| t.starts_with(p))); let button = |k: &[&str]| l.iter().any(|(r, t)| matches!(r.as_str(), "button" | "link") && k.contains(&t.trim()));
    if plays { None } else if button(&["start free trial", "start your free trial", "start my free trial", "try it free", "subscribe now", "subscribe to premium", "get premium", "rent or buy"]) { Some("a subscription") } else { None }
}
/// A price on such a page, the monthly one before others, as it stands there.
pub fn price_seen<'a>(labels: impl Iterator<Item = &'a str>) -> String {
    let find = |l: &str| -> Option<String> { let i = l.find(['₹', '$', '€', '£', '¥']).or_else(|| l.find("Rs"))?; let t: String = l[i..].chars().take(28).collect(); let n = t.chars().position(|c| c.is_ascii_digit()).filter(|n| *n < 5)?; let end = t.char_indices().skip(n).find(|(_, c)| !c.is_ascii_digit() && !",. ".contains(*c)).map_or(t.len(), |x| x.0); let sum = t[..end].trim_end_matches(['.', ',', ' ']).to_string(); let low = l[i..].to_lowercase(); let per = [("month", " a month"), ("/mo", " a month"), ("year", " a year"), ("/yr", " a year"), ("week", " a week")].iter().find_map(|(k, w)| low.find(k).filter(|p| *p < 40).map(|p| (p, *w))).map_or("", |x| x.1); Some(sum + per) };
    let all: Vec<String> = labels.filter(|l| l.chars().count() < 200).filter_map(find).collect(); all.iter().find(|p| p.contains("month")).or(all.first()).cloned().unwrap_or_default()
}
/// The question before money is spent: what, how much, whose account, and what does not fit.
pub fn question(thing: &str, deal: &Deal, said: &str, account: &Account, lines: &[String]) -> String {
    let at = find(&deal.item, lines); let short = |s: &str, n: usize| if s.chars().count() > n { s.chars().take(n).collect::<String>() + "…" } else { s.to_string() };
    let item = match at { Some(i) => { let l = short(lines[i].trim_start_matches(['•', '-', ' ']), 90); if deal.size.is_empty() || words(&l).contains(&deal.size.to_lowercase()) { l } else { format!("{l}, size {}", deal.size) } } None if deal.item.is_empty() => "not found on this page".into(), None => format!("{} (not found on this page)", short(&deal.item, 70)) };
    let sum = total(lines).map(|t| t.1).or_else(|| at.and_then(|i| price_at(i, lines)).map(|p| format!("{} for the item, no total shown yet", p.1))).unwrap_or("not shown on this page".into());
    let date = if deal.date.is_empty() { String::new() } else { format!("\nDate: {}", short(&deal.date, 40)) }; let bad = if deal.item.is_empty() { vec![] } else { deal.wrong(said, lines).into_iter().filter(|b| !b.ends_with("is not on this page")).collect() };
    format!("{thing}: this may spend money or bind you.\nItem: {item}{date}\nTotal: {sum}\nAccount: {}{}\nGo ahead?", account.shown(), if bad.is_empty() { String::new() } else { format!("\nCareful: {}", bad.join("; ")) })
}

#[cfg(test)]
mod tests { use super::*;
    fn l(s: &[&str]) -> Vec<String> { s.iter().map(|x| x.to_string()).collect() }
    #[test] fn another_thing_drops_the_old_price() { let mut d = Deal::default(); let n = |i: &str, p: &str| serde_json::json!({"item": i, "price": p}); d.note(&n("Kora backpack", "₹900")); d.note(&n("Kora backpack", "")); assert_eq!(d.price, "₹900"); d.note(&n("Veda backpack", "")); assert_eq!(d.price, "") }
    #[test] fn an_offer_is_only_ever_refused() { let b = ("text", "Sign up for our newsletter"); assert_eq!(in_the_way(&[b, ("button", "Yes please"), ("button", "No thanks")]).map(|x| x.0), Some(2)); assert!(in_the_way(&[b, ("button", "Yes please")]).is_none()) }
    #[test] fn who_is_signed_in() {
        let a = |v: &[(&str, &str)]| account(v.iter().copied()); let name = |s: &str| Account::In(s.into());
        assert_eq!(a(&[("link", "Hello, Asha Rao")]), name("Asha Rao")); assert_eq!(a(&[("link", "Hello, asha Account & Lists")]), name("asha")); assert_eq!(a(&[("button", "Google Account: Asha Rao (a@b.c)")]), name("Asha Rao")); assert_eq!(a(&[("link", "Sign out")]), name(""));
        assert_eq!(a(&[("link", "Hello, sign in Account & Lists")]), Account::Out); assert_eq!(a(&[("link", "Login")]), Account::Out); assert_eq!(a(&[("text", "Hello, sign in")]), Account::Out); assert_eq!(a(&[("link", "Hi, Asha"), ("link", "Log in to another account")]), name("Asha"));
        for t in ["Hi there", "Hi, how can we help you?", "Welcome to our shop", "Hello world"] { assert_eq!(a(&[("text", t)]), Account::Unknown, "{t}") } assert_eq!(a(&[("text", "You can sign in later")]), Account::Unknown);
        assert!(one_click_sign_in("Continue with Google")); assert!(one_click_sign_in("Sign in with Apple")); assert!(!one_click_sign_in("Google Pixel 10"));
        assert!(profile("button", "Profile")); assert!(!profile("link", "Delete my account")); assert!(!profile("text", "Profile"));
        assert!(sign_in_page([("field", "Password", "(hidden)")].into_iter())); assert!(sign_in_page([("heading", "Sign in", "")].into_iter())); assert!(!sign_in_page([("link", "Sign in", "")].into_iter()));
    }
    #[test] fn passwords_and_codes_are_seen() {
        for f in ["Password", "Enter OTP", "CVV", "UPI PIN", "Verification code", "Card number", "PIN"] { assert!(secret_field(f, ""), "{f}") } assert!(secret_field("x", "(hidden)")); for f in ["PIN code", "Pincode", "Enter delivery pincode", "Coupon code", "Search", "Email", "Shopping list"] { assert!(!secret_field(f, ""), "{f}") }
        for b in ["Sign in", "Log in", "Continue with Google", "Verify", "Sign in with OTP"] { assert!(signs_in(b), "{b}") } for b in ["Search", "Add to basket", "Continue on website"] { assert!(!signs_in(b), "{b}") }
    }
    #[test] fn everything_that_binds_is_seen() {
        for b in ["Place order", "Place your order", "Buy now", "BUY NOW", "Proceed to pay", "Proceed to Buy (2 items)", "Confirm booking", "Reserve", "Reserve a table", "Book now", "Book", "Request to book", "Pay ₹1,299.00 now with your HDFC card ending 1234 and earn points", "Pay with UPI", "Continue to payment", "Swipe to pay", "Start free trial", "Renew", "Confirm and pay", "Complete booking", "Pre-order", "Order now", "Subscribe", "अभी खरीदें"] { assert!(binds("button", b), "{b}"); if b.split(' ').count() < 9 { assert!(binds("link", b), "link {b}") } }
        for t in ["Place order", "Buy now", "Confirm booking", "Proceed to pay"] { for r in ["text", "row", "heading", "tab"] { assert!(binds(r, t), "{r} {t}") } }
        for b in ["Add to basket", "Add to cart", "Search", "My orders", "My bookings", "View booking", "Size 9", "Continue shopping", "Next page", "Under ₹2,000"] { assert!(!binds("button", b), "{b}") } for t in ["Your order has shipped", "How to book a table in Pune", "Reserve Bank of India raises rates", "Delivery by Friday"] { assert!(!binds("text", t), "{t}") }
        for b in ["Continue", "Confirm", "Submit", "Yes, I agree", "Proceed"] { assert!(vague(b), "{b}") } for b in ["Accept all", "Accept cookies", "Continue shopping", "Search", "Continue on website"] { assert!(!vague(b), "{b}") }
        assert!(checkout("https://x.in/a", ["Order total: ₹99"].into_iter())); assert!(checkout("https://x.in/checkout", [].into_iter())); assert!(!checkout("https://x.in/shoes", ["Nice shoes"].into_iter())); assert!(!checkout("https://www.amazon.in/s", ["Pay On Delivery", "Eligible for Pay On Delivery"].into_iter()));
        assert!(paying_address("https://x.in/pay")); assert!(paying_address("https://x.in/buy/7?a=1")); assert!(!paying_address("https://x.in/how-to-buy-shoes")); assert!(!paying_address("https://pay.google.com/"));
        assert!(personal("button", "Add to Cart")); assert!(personal("link", "My orders")); assert!(!personal("link", "Basket weaving for all")); assert!(!personal("button", "Search"));
    }
    #[test] fn a_page_that_wants_something_first() {
        let w = |l: &[(&'static str, &'static str)]| wall(l.iter().map(|x| (x.0, x.1, "")));
        assert_eq!(w(&[("heading", "Subscribe to watch this episode"), ("button", "Start free trial")]), Some("a subscription")); assert_eq!(w(&[("text", "This title isn’t available in your country")]), Some("another country")); assert_eq!(w(&[("text", "Please sign in to watch")]), Some("a sign-in")); assert_eq!(w(&[("button", "Start your free trial")]), Some("a subscription"));
        assert_eq!(w(&[("button", "Start free trial"), ("button", "Play video"), ("heading", "Episode 12")]), None); assert_eq!(w(&[("link", "Sign in"), ("heading", "Episode 12")]), None);
        assert_eq!(price_seen(["Yearly ₹999 / year", "Fan ₹79/month after the trial"].into_iter()), "₹79 a month"); assert_eq!(price_seen(["Only $7.99 per month."].into_iter()), "$7.99 a month"); assert_eq!(price_seen(["Episode 12", "$ome text"].into_iter()), "");
    }
    #[test] fn prices() {
        let n = |s: &str| amounts(s).into_iter().map(|a| a.0).collect::<Vec<_>>(); assert_eq!(n("₹1,29,999 MRP ₹1,50,000.50"), vec![12999900, 15000050]); assert_eq!(n("Rs. 499"), vec![49900]); assert_eq!(n("1200 rupees"), vec![120000]); assert_eq!(n("4.3 stars, 1,200 ratings, size 9, 30 litre"), Vec::<i64>::new()); assert_eq!(amounts("₹1,799")[0].1, "₹1,799");
        assert_eq!(total(&l(&["Subtotal", "₹900", "Total savings: ₹50", "Delivery: ₹40", "Order total:", "₹940"])).unwrap().1, "₹940"); assert_eq!(total(&l(&["Total: ₹1,399"])).unwrap().0, 139900); assert!(total(&l(&["Kora shoes", "₹1,799"])).is_none());
        assert_eq!(wish("shoes under 2000 rupees in size 9"), Some(Price::Max(200000))); assert_eq!(wish("a phone below 15k"), Some(Price::Max(1500000))); assert_eq!(wish("not more than ₹1,500"), Some(Price::Max(150000))); assert_eq!(wish("a TV under 1.5 lakh"), Some(Price::Max(15000000))); assert_eq!(wish("backpack for 1199 rupees"), Some(Price::Exactly(119900)));
        for s in ["leave after 8 in the evening", "something under 5 minutes", "a run under 200 km", "a table for 4", "for more than 500 rupees"] { assert!(!matches!(wish(s), Some(Price::Max(_))), "{s}") } assert_eq!(wish("under 1000 rupees, no, under 2000 rupees"), Some(Price::Max(200000))); assert_eq!(money(12999900), "1,29,999"); assert_eq!(money(119900), "1,199");
    }
    #[test] fn the_basket_must_be_seen() {
        assert!(in_basket("https://x.in/basket", &[])); assert!(in_basket("https://x.in/gp/cart/view.html", &[])); assert!(in_basket("https://x.in/p/1", &l(&["Added to cart"]))); assert!(!in_basket("https://x.in/p/1", &l(&["Kora shoes", "Please choose a size first.", "Add to basket"]))); assert!(!in_basket("https://x.in/p/1", &l(&["Your basket is empty."])));
        assert!(only_basket("Put the shoes into my basket")); assert!(!only_basket("Put it into the basket and go to checkout")); assert!(!only_basket("Buy the shoes")); assert!(wants_all("Book me a bus")); assert!(!wants_all("Put it into the basket")); assert!(!wants_all("fill the cart but do not order"));
        let mut d = Deal::default(); d.note(&serde_json::json!({"item": "Kora shoes", "price": "₹1,839"})); assert!(d.wrong("", &l(&["Kora shoes ₹1,799", "Order total: ₹1,839"])).is_empty()); // it noted the total
    }
    #[test] fn buy_now_is_no_way_into_the_basket() { for s in ["Put the black Kora running shoes in size 8 into my basket", "Add the lamp to my cart"] { assert!(basket_wanted(s), "{s}") } for s in ["Buy the lamp", "Add it to the cart and check out", "Put it in the basket and order it", "Recharge my phone with 299"] { assert!(!basket_wanted(s), "{s}") } }
    #[test] fn a_cheaper_one_is_not_passed_over() {
        let said = "Find running shoes under 2000 rupees in size 9 and put the cheapest pair into the basket"; let link = |n: &str, u: &str| (n.to_string(), format!("https://x.in/p/{u}"));
        let links = [link("Kora running shoes, black", "kora"), link("Tez Lite running shoes, grey", "tez"), link("Veda Run 2 running shoes, blue", "veda"), link("Chalo walking shoes, brown", "chalo"), link("Gold watch, 80% off today only", "ad")];
        let list = l(&["Gold watch, 80% off today only", "Kora running shoes, black", "₹1,799", "MRP ₹2,499", "Tez Lite running shoes, grey", "Save ₹500", "₹1,199", "Veda Run 2 running shoes, blue", "₹1,499", "Chalo walking shoes, brown", "₹999"]);
        let mut d = Deal::default(); d.remember(said, "https://x.in/search?q=a", "Search - Shop", &list, &links, &[]); assert_eq!(d.seen.iter().map(|s| s.price).collect::<Vec<_>>(), vec![179900, 119900, 149900, 99900]);
        d.note(&serde_json::json!({"item": "Kora running shoes, black", "price": "₹1,799", "size": "9"})); assert_eq!(d.cheaper_one(said).unwrap().name, "Tez Lite running shoes, grey"); // not the walking shoes
        d.remember(said, "https://x.in/p/tez", "Tez Lite running shoes, grey - Shop", &l(&["Tez Lite running shoes, grey", "₹1,199"]), &[], &[("8", false), ("9 (sold out)", true)]); assert_eq!(d.cheaper_one(said).unwrap().name, "Veda Run 2 running shoes, blue"); assert_eq!(d.is_cheapest(said), None);
        assert_eq!(d.honest(said, "It is in the basket. It is the cheapest pair."), "It is in the basket."); assert!(d.honest(said, "This is the cheapest pair.").contains("not checked")); assert!(d.cheaper_one("Put the Kora running shoes into the basket").is_none());
        d.note(&serde_json::json!({"item": "Veda Run 2 running shoes, blue", "price": "₹1,499"})); assert!(d.cheaper_one(said).is_none()); assert_eq!(d.is_cheapest(said), Some(3)); assert_eq!(d.honest(said, "This is the cheapest pair."), "This is the cheapest pair.");
        let mut u = Deal::default(); u.note(&serde_json::json!({"item": "Sneaker X", "price": "₹900"})); assert!(u.cheaper_one(said).is_none() && u.is_cheapest(said).is_none() && !cheapest(&u.honest(said, "Added. It is the cheapest one.")) && cheapest(&Deal::default().honest(said, "The cheapest is Veda."))); // nothing read, or another kind: never blocks, never claims
        u.remember(said, "https://x.in/l", "List", &l(&["Kora running shoes, black", "Free delivery", "Tez Lite running shoes, grey"]), &links, &[]); assert!(u.seen.is_empty());
    }
    #[test] fn days() { for s in ["5 January", "Jan 5th", "Tue, 5 Jan 2027", "05/01/2027", "2027-01-05"] { assert_eq!(dates(s), vec![(5, 1)], "{s}") } assert!(dates("Mark 5 items").is_empty()); assert!(dates("It may rain").is_empty()) }
    #[test] fn waiting_words() { for s in ["Loading…", "Loading more…", "Please wait while we find buses", "Searching for the best fares…"] { assert!(loading(s), "{s}") } for s in ["Loading dock shelves, steel", "Searching for shoes", "Shoes"] { assert!(!loading(s), "{s}") } }
    #[test] fn boxes_in_the_way() {
        let c = [("text", "We use cookies and similar tools."), ("button", "Accept all"), ("button", "Only necessary cookies")]; assert_eq!(in_the_way(&c), Some((2, "a cookie box"))); assert_eq!(in_the_way(&c[..2]), None);
        assert_eq!(in_the_way(&[("text", "Shopping is better in our app!"), ("button", "Open the app"), ("button", "Continue on website")]), Some((2, "an app offer"))); assert_eq!(in_the_way(&[("text", "Save your changes?"), ("button", "Not now")]), None); assert_eq!(in_the_way(&[("button", "Close ad")]).map(|x| x.0), Some(0));
    }
    #[test] fn the_notepad_is_compared_with_the_page() {
        let mut d = Deal::default(); assert!(d.note(&serde_json::json!({"item": "Kora running shoes, black", "price": "₹1,799", "size": "8"}))); assert_eq!(d.line(), "Kora running shoes, black, size 8, ₹1,799");
        let ok = l(&["Your basket", "Kora running shoes, black, size 8, quantity 1, ₹1,799", "Total: ₹1,799"]); assert!(d.wrong("Kora shoes size 8 under 2000 rupees", &ok).is_empty());
        assert!(d.wrong("under 1500 rupees", &ok)[0].contains("more than your 1,500")); assert!(d.wrong("", &l(&["Tez Lite running shoes, grey"]))[0].contains("not on this page")); assert!(d.wrong("", &l(&["Kora running shoes, black, size 9, ₹1,999"])).len() == 2);
        assert!(d.wrong("for 1 January", &l(&["Kora running shoes, black, size 8, ₹1,799", "Arrives 2 January"]))[0].contains("1 jan"));
    }
    #[test] fn the_question_shows_item_total_and_account() {
        let mut d = Deal::default(); d.note(&serde_json::json!({"item": "Kora running shoes, black", "price": "₹1,799", "size": "8"})); let p = l(&["Kora running shoes, black, size 8, quantity 1, ₹1,799", "Delivery: ₹40", "Order total: ₹1,839"]);
        let q = question("“Place order”", &d, "buy the Kora shoes", &Account::In("Asha Rao".into()), &p); for x in ["Place order", "Kora running shoes, black, size 8", "Total: ₹1,839", "Account: Asha Rao"] { assert!(q.contains(x), "{q}") } assert!(!q.contains("Careful"));
        let q = question("“Place order”", &d, "for 1500 rupees", &Account::Unknown, &p); assert!(q.contains("Careful") && q.contains("Account: not shown"), "{q}"); let q = question("“Pay”", &Deal::default(), "", &Account::Unknown, &[]); assert!(q.contains("Total: not shown") && q.contains("Item: not found"), "{q}");
    }
}
