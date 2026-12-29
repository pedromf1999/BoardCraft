//! Pictures from the internet: the one that is at an address, or the one
//! that the page there shows. Goes only to that address and to the pictures
//! that its page names.

mod page;

use std::net::IpAddr;
use std::thread;
use std::time::Duration;

use board_core::picture;
use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};

use page::Page;

/// The most that is read of a page, a picture and a PDF.
const PAGE_BYTES: u64 = 3_000_000;
const PICTURE_BYTES: u64 = 40_000_000;
/// Smaller pictures are buttons and logos.
const SMALLEST_PICTURE: u32 = 100;
const ICON_SIDE: u32 = 128;
/// What this program is called on the internet: only its name.
const AGENT: &str = concat!(
    "Mozilla/5.0 (compatible; BoardCraft/",
    env!("CARGO_PKG_VERSION"),
    ")"
);

/// Why there is no picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The site answered with this number.
    Refused(u16),
    Unreachable,
    Stopped,
    BadPdf,
    BadPicture,
    /// The page shows none.
    NoPicture,
}

/// Which addresses may be gone to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// All that a browser would reach: for what the person asks for.
    All,
    /// Not this computer, nor others in the same house or office: for
    /// addresses that somebody else came up with.
    Public,
}

/// How addresses are asked.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    pub wait: Duration,
    pub reach: Reach,
}

impl Default for Way {
    /// Some shops take their time.
    fn default() -> Self {
        Self {
            wait: Duration::from_secs(25),
            reach: Reach::All,
        }
    }
}

pub struct Answer {
    pub bytes: Vec<u8>,
    kind: String,
    /// Where it came from in the end.
    address: String,
}

pub struct Preview {
    pub picture: Vec<u8>,
    pub title: String,
    pub icon: Option<Vec<u8>>,
}

/// Finds only computers that anybody on the internet can reach. It is asked
/// again for every address that a site sends on to.
#[derive(Debug, Default)]
struct OnlyPublic(DefaultResolver);

impl Resolver for OnlyPublic {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let mut public = self.empty();
        for address in &self.0.resolve(uri, config, timeout)? {
            if is_public(address.ip()) {
                public.push(*address);
            }
        }
        if public.is_empty() {
            return Err(ureq::Error::HostNotFound);
        }
        Ok(public)
    }
}

fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => {
            let [a, b, ..] = address.octets();
            let is_shared = a == 100 && (64..128).contains(&b);
            !(a == 0
                || a >= 224
                || is_shared
                || address.is_private()
                || address.is_loopback()
                || address.is_link_local()
                || address.is_documentation())
        }
        IpAddr::V6(address) => {
            if let Some(inside) = address.to_ipv4_mapped() {
                return is_public(inside.into());
            }
            // All that is given out for the internet starts with these.
            address.segments()[0] & 0xe000 == 0x2000
        }
    }
}

/// What is at an address, and no more of it than `most`.
///
/// # Errors
///
/// When the site does not give it.
pub fn get(address: &str, most: u64, way: Way) -> Result<Answer, Problem> {
    use std::io::Read;
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(way.wait))
        .user_agent(AGENT)
        .build();
    let agent = match way.reach {
        Reach::All => ureq::Agent::new_with_config(config),
        Reach::Public => {
            ureq::Agent::with_parts(config, DefaultConnector::default(), OnlyPublic::default())
        }
    };
    let mut answer = agent
        .get(address)
        .header("Accept-Language", "en,*;q=0.5")
        .call()
        .map_err(|error| match error {
            ureq::Error::StatusCode(code) => Problem::Refused(code),
            _ => Problem::Unreachable,
        })?;
    let kind = answer.headers().get("content-type");
    let kind = kind.and_then(|kind| kind.to_str().ok()).unwrap_or("");
    let kind = kind.to_ascii_lowercase();
    let address = ureq::ResponseExt::get_uri(&answer).to_string();
    let mut bytes = Vec::new();
    let most = if kind.contains("pdf") {
        PICTURE_BYTES
    } else {
        most
    };
    answer
        .body_mut()
        .as_reader()
        .take(most)
        .read_to_end(&mut bytes)
        .map_err(|_| Problem::Stopped)?;
    Ok(Answer {
        bytes,
        kind,
        address,
    })
}

/// The picture at an address: the one that is there, or the main one of the
/// page.
///
/// # Errors
///
/// When there is none, or the site does not give it.
pub fn preview(link: &str, way: Way) -> Result<Preview, Problem> {
    if let Some(video) = page::video(link)
        && let Some(preview) = video_preview(&video, link, way)
    {
        return Ok(preview);
    }
    let answer = get(link, PAGE_BYTES, way)?;
    let name = file_title(&answer.address);
    if picture::is_pdf(&answer.bytes) {
        let is_readable = picture::size_of(&answer.bytes, 0).is_some();
        if !is_readable {
            return Err(Problem::BadPdf);
        }
        return Ok(Preview {
            picture: answer.bytes,
            title: name,
            icon: None,
        });
    }
    if answer.kind.starts_with("image/") {
        let bytes = whole_picture(link, answer, way)?;
        return Ok(Preview {
            picture: bytes,
            title: name,
            icon: None,
        });
    }
    let words = String::from_utf8_lossy(&answer.bytes);
    let page = Page::read(&words, &answer.address);
    let icons = page.icons.clone();
    let icon = thread::spawn(move || icons.iter().take(4).find_map(|icon| small_icon(icon, way)));
    let found = page.pictures.iter().take(6).find_map(|address| {
        let answer = get(address, PICTURE_BYTES, way).ok()?;
        let size = picture::size_of(&answer.bytes, 0)?;
        let is_whole = !picture::is_pdf(&answer.bytes);
        (is_whole && size.iter().all(|side| *side >= SMALLEST_PICTURE)).then_some(answer.bytes)
    });
    let icon = icon.join().ok().flatten();
    match found {
        Some(picture) => Ok(Preview {
            picture,
            title: page.title,
            icon,
        }),
        None => Err(Problem::NoPicture),
    }
}

/// A picture that is itself the link may be larger than a page.
fn whole_picture(link: &str, answer: Answer, way: Way) -> Result<Vec<u8>, Problem> {
    let bytes = if answer.bytes.len() as u64 >= PAGE_BYTES {
        get(link, PICTURE_BYTES, way)?.bytes
    } else {
        answer.bytes
    };
    match picture::size_of(&bytes, 0) {
        Some(_) => Ok(bytes),
        None => Err(Problem::BadPicture),
    }
}

/// The cover of a video, which YouTube gives away without its page.
fn video_preview(video: &str, link: &str, way: Way) -> Option<Preview> {
    let covers = ["maxresdefault", "hqdefault"];
    let picture = covers.iter().find_map(|cover| {
        let address = format!("https://i.ytimg.com/vi/{video}/{cover}.jpg");
        let bytes = get(&address, PICTURE_BYTES, way).ok()?.bytes;
        let [width, _] = picture::size_of(&bytes, 0)?;
        // 120 pixels wide is their picture for "there is none".
        (width > 200).then_some(bytes)
    })?;
    let about = format!(
        "https://www.youtube.com/oembed?format=json&url=https://www.youtube.com/watch?v={video}"
    );
    let title = get(&about, PAGE_BYTES, way).ok().and_then(|answer| {
        let about: serde_json::Value = serde_json::from_slice(&answer.bytes).ok()?;
        Some(about.get("title")?.as_str()?.to_owned())
    });
    Some(Preview {
        picture,
        title: title.unwrap_or_else(|| page::site(link)),
        icon: small_icon("https://www.youtube.com/favicon.ico", way),
    })
}

/// An icon as a PNG that is not larger than needed.
fn small_icon(address: &str, way: Way) -> Option<Vec<u8>> {
    let bytes = get(address, PAGE_BYTES, way).ok()?.bytes;
    let bytes = page::picture_in_icon(&bytes).unwrap_or(bytes);
    let icon = image::load_from_memory(&bytes).ok()?;
    let icon = if icon.width().max(icon.height()) > ICON_SIDE {
        icon.resize(ICON_SIDE, ICON_SIDE, image::imageops::FilterType::Triangle)
    } else {
        icon
    };
    let icon = icon.into_rgba8();
    picture::as_png(&icon, [icon.width(), icon.height()])
}

/// `Data Sheet` of `https://site/files/Data%20Sheet.pdf`
fn file_title(address: &str) -> String {
    let path = address.split(['?', '#']).next().unwrap_or("");
    let name = path.rsplit('/').next().unwrap_or("");
    let name = page::without_codes(name);
    let stem = name
        .rsplit_once('.')
        .map_or(name.as_str(), |(stem, _)| stem);
    stem.replace(['_', '+'], " ").trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_internet_is_public() {
        let public = ["8.8.8.8", "100.63.0.1", "2606:4700::1111", "::ffff:1.1.1.1"];
        let own = [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "::1",
            "::",
            "fe80::1",
            "fd00::1",
            "::ffff:192.168.1.1",
        ];
        assert!(
            public
                .iter()
                .all(|address| is_public(address.parse().unwrap()))
        );
        assert!(
            !own.iter()
                .any(|address| is_public(address.parse().unwrap()))
        );
    }

    #[test]
    fn what_is_in_the_house_is_only_for_the_person() {
        use std::io::{Read, Write};
        let house = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = format!("http://{}/a.png", house.local_addr().unwrap());
        let way = Way {
            wait: Duration::from_secs(5),
            reach: Reach::Public,
        };
        let refused = get(&address, 100, way).err();
        assert_eq!(refused, Some(Problem::Unreachable));
        let server = thread::spawn(move || {
            let (mut stream, _) = house.accept().unwrap();
            let _ = stream.read(&mut [0; 2000]);
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhi");
        });
        let way = Way {
            reach: Reach::All,
            ..way
        };
        assert_eq!(get(&address, 100, way).ok().unwrap().bytes, b"hi");
        server.join().unwrap();
    }
}
