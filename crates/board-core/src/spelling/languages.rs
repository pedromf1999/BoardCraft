//! The languages that can be checked, and where their words come from.
//!
//! English is part of the program. The licences of some of the others (GPL
//! for German and Italian, unclear for Portugal's) do not go with ours, so
//! those are fetched once, when the user asks. The files are those that
//! ArtCraft's language packs are made of (`language-data/manifest.toml` in
//! `storytold/craft-i18n`), named by commit and hash, so that nobody can put
//! others in their place.

/// A language that notes can be written in.
#[derive(Debug, PartialEq, Eq)]
pub struct Language {
    pub id: &'static str,
    pub name: &'static str,
    pub source: Source,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Source {
    /// Part of the program.
    Included,
    Internet(&'static [File]),
}

/// A file to fetch.
#[derive(Debug, PartialEq, Eq)]
pub struct File {
    /// What it is called on this computer.
    pub name: &'static str,
    /// Its place in the collection.
    path: &'static str,
    pub size: usize,
    pub sha256: &'static str,
}

/// LibreOffice's collection of dictionaries, as it was on one day.
const COLLECTION: &str = "https://raw.githubusercontent.com/LibreOffice/dictionaries/\
    4f1df64b2e8e14751aa7c2205d170ca016071315/";

impl File {
    pub fn address(&self) -> String {
        format!("{COLLECTION}{}", self.path)
    }
}

impl Language {
    /// How much there is to fetch, in bytes.
    pub fn size(&self) -> usize {
        match self.source {
            Source::Included => 0,
            Source::Internet(files) => files.iter().map(|file| file.size).sum(),
        }
    }
}

pub fn language(id: &str) -> Option<&'static Language> {
    LANGUAGES.iter().find(|language| language.id == id)
}

/// In the order of the settings.
pub const LANGUAGES: &[Language] = &[
    Language {
        id: "pt-pt",
        name: "Português (Portugal)",
        source: Source::Internet(PORTUGAL),
    },
    Language {
        id: "pt-br",
        name: "Português (Brasil)",
        source: Source::Internet(BRAZIL),
    },
    Language {
        id: "en",
        name: "English",
        source: Source::Included,
    },
    Language {
        id: "es",
        name: "Español",
        source: Source::Internet(SPANISH),
    },
    Language {
        id: "fr",
        name: "Français",
        source: Source::Internet(FRENCH),
    },
    Language {
        id: "de",
        name: "Deutsch",
        source: Source::Internet(GERMAN),
    },
    Language {
        id: "it",
        name: "Italiano",
        source: Source::Internet(ITALIAN),
    },
];

const PORTUGAL: &[File] = &[
    File {
        name: "spelling.aff",
        path: "pt_PT/pt_PT.aff",
        size: 95089,
        sha256: "975a209fcc892cb382fa5f34a28c391a39668661ce373ae071287809c5fcae24",
    },
    File {
        name: "spelling.dic",
        path: "pt_PT/pt_PT.dic",
        size: 1485977,
        sha256: "e29ba2d7aa8a2ad43e9cb46ac6473064b661545c87002aea90e18899d98d3cc9",
    },
    File {
        name: "LICENCES/README_pt_PT.txt",
        path: "pt_PT/README_pt_PT.txt",
        size: 1106,
        sha256: "36de7d88a406a4947bf646a64145f00827566808988632e3df969aa95776060c",
    },
    File {
        name: "LICENCES/LICENSES.txt",
        path: "pt_PT/LICENSES.txt",
        size: 1830,
        sha256: "d2c1cfe2e2dd81c651aec3fda5d1b4b4e7679b9e04f8cdc37586e521837384d1",
    },
];

const BRAZIL: &[File] = &[
    File {
        name: "spelling.aff",
        path: "pt_BR/pt_BR.aff",
        size: 979792,
        sha256: "21d8ad2a769a60e17e2b5ea4ef11d4d593a58b9e2a82d642ef82d6a4c5523865",
    },
    File {
        name: "spelling.dic",
        path: "pt_BR/pt_BR.dic",
        size: 4477695,
        sha256: "a38bfb26b68ece2834e79fe83e48d5792652970ace12db89d1b9674bf9933183",
    },
    File {
        name: "LICENCES/README_en.txt",
        path: "pt_BR/README_en.txt",
        size: 1461,
        sha256: "bb064f3db7ba5f5536da7d079773f692c5f928822e8aebc3d78259ff6cceb9e5",
    },
];

const SPANISH: &[File] = &[
    File {
        name: "spelling.aff",
        path: "es/es_ES.aff",
        size: 169202,
        sha256: "e73a9bf8e1383f4986a5dc9e2fbed49371c0c61f511c626d15586bd433c1cad9",
    },
    File {
        name: "spelling.dic",
        path: "es/es_ES.dic",
        size: 715989,
        sha256: "6975dddec3d5d2c676069537bc67b4b5f786c65c5d4cf6703a82acf779ac9ec1",
    },
    File {
        name: "LICENCES/LICENSE.md",
        path: "es/LICENSE.md",
        size: 991,
        sha256: "2b70fd5cb8d3b34cc6ae322c969557a2270b99017594addb2531ef5ffd9e1b17",
    },
    File {
        name: "LICENCES/README_hunspell_es.txt",
        path: "es/README_hunspell_es.txt",
        size: 2615,
        sha256: "0b5c39a863ecb61f5c5631ec1cd977667ef9bda6da6f90e80e9fc0edcbfadd97",
    },
];

const FRENCH: &[File] = &[
    File {
        name: "spelling.aff",
        path: "fr_FR/dictionaries/fr.aff",
        size: 199870,
        sha256: "c176610cd5dc4846806a65ddd029f422d87978bf58f224aa44222662a16a2de5",
    },
    File {
        name: "spelling.dic",
        path: "fr_FR/dictionaries/fr.dic",
        size: 1236490,
        sha256: "b78a868e31dd6e373b6c3217969afb898a9acde828a5e7ef97308da42218c88c",
    },
    File {
        name: "LICENCES/README_dict_fr.txt",
        path: "fr_FR/dictionaries/README_dict_fr.txt",
        size: 2758,
        sha256: "4a25abf740ad6ba5e8d0cfc0d2ffadc3c13c303f8fe389f323b061a389350f83",
    },
];

const GERMAN: &[File] = &[
    File {
        name: "spelling.aff",
        path: "de/de_DE_frami.aff",
        size: 19067,
        sha256: "646bf3333ac69c23e9d794533ee5241d6f755c359e8fe10a648f87613743d594",
    },
    File {
        name: "spelling.dic",
        path: "de/de_DE_frami.dic",
        size: 4356903,
        sha256: "4ca3c958b0e5545910999bc246f668840bf8ede3df8e5e6790d05edd5a586c38",
    },
    File {
        name: "LICENCES/README_extension_owner.txt",
        path: "de/README_extension_owner.txt",
        size: 1444,
        sha256: "7662cbc363fdee12bc03a5295148587bb76923c121792a401115e654fea37b5c",
    },
    File {
        name: "LICENCES/README_de_DE_frami.txt",
        path: "de/README_de_DE_frami.txt",
        size: 752,
        sha256: "c141f4f79c428b7348b5012836f4ad3db4d124f288f15effc22696dc876512ae",
    },
    File {
        name: "LICENCES/COPYING_GPLv2",
        path: "de/COPYING_GPLv2",
        size: 17992,
        sha256: "e7431ac20e815b6797369e802f9e4bb1b0082485060d8b096235f035d741bd89",
    },
    File {
        name: "LICENCES/COPYING_GPLv3",
        path: "de/COPYING_GPLv3",
        size: 35147,
        sha256: "8ceb4b9ee5adedde47b31e975c1d90c73ad27b6b165a1dcd80c7c545eb65b903",
    },
];

const ITALIAN: &[File] = &[
    File {
        name: "spelling.aff",
        path: "it_IT/it_IT.aff",
        size: 70054,
        sha256: "951afaa19272f13555b8823e8bcf9ccf78f8fe1a07835bdfb912ab3e4d537c2b",
    },
    File {
        name: "spelling.dic",
        path: "it_IT/it_IT.dic",
        size: 1295083,
        sha256: "bae1e3501dcd2a923669592493b3fde6c02aae7c7aab83bf5e5b49077e73dd64",
    },
    File {
        name: "LICENCES/README_it_IT.txt",
        path: "it_IT/README_it_IT.txt",
        size: 38902,
        sha256: "34c3e93595cf3cf5f3afc9bc0d98eea12593750383f1e82ed1d3ca29f9681283",
    },
];
