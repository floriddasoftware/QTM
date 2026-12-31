use quantom_value::{Perm, QuantPerm};
use bip39::{Language, Mnemonic};
use bitcoin::bip32::{DerivationPath, Xpriv, Xpub};
use bitcoin::secp256k1::Secp256k1;
use bitcoin::NetworkKind;
use sha2::{Digest, Sha256};
use thiserror::Error;
use std::str::FromStr;

// ─────────────────────────────────────────────
// Errors
// ─────────────────────────────────────────────

#[derive(Debug, Error)]
pub enum BIP39Error {
    #[error("Invalid mnemonic phrase: {0}")]
    InvalidMnemonic(String),

    #[error("Invalid mnemonic language")]
    InvalidLanguage,

    #[error("Invalid entropy length: expected {expected}, got {actual}")]
    InvalidEntropyLength {
        expected: usize,
        actual: usize,
    },

    #[error("Unsupported word count: {0}")]
    UnsupportedWordCount(usize),

    #[error("Invalid derivation path: {0}")]
    InvalidDerivationPath(String),

    #[error("BIP-32 derivation failed: {0}")]
    Derivation(String),
}

// ─────────────────────────────────────────────
// BIP-39 Languages
// ─────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BIP39Language {
    English,
    ChineseSimplified,
    ChineseTraditional,
    French,
    Italian,
    Japanese,
    Korean,
    Spanish,
    Czech,
    Portuguese,
}

impl BIP39Language {
    pub fn to_bip39_language(self) -> Language {
        match self {
            Self::English => Language::English,
            Self::ChineseSimplified => Language::ChineseSimplified,
            Self::ChineseTraditional => Language::ChineseTraditional,
            Self::French => Language::French,
            Self::Italian => Language::Italian,
            Self::Japanese => Language::Japanese,
            Self::Korean => Language::Korean,
            Self::Spanish => Language::Spanish,
            Self::Czech => Language::Czech,
            Self::Portuguese => Language::Portuguese,
        }
    }

    fn all() -> [Self; 10] {
        [
            Self::English,
            Self::ChineseSimplified,
            Self::ChineseTraditional,
            Self::French,
            Self::Italian,
            Self::Japanese,
            Self::Korean,
            Self::Spanish,
            Self::Czech,
            Self::Portuguese,
        ]
    }
}

// ─────────────────────────────────────────────
// Standard BIP-39 Material
// ─────────────────────────────────────────────

#[derive(Clone)]
pub struct Bip39Material {
    /// Original BIP-39 PBKDF2-HMAC-SHA512 output.
    /// This is the standard 512-bit / 64-byte seed.
    pub seed: [u8; 64],

    /// Independent 32-byte QTM PERM conditioning value.
    pub perm_entropy: [u8; 32],

    /// Original BIP-39 word-list indices.
    pub mnemonic_indices: Option<[u16; 12]>,
}

// ─────────────────────────────────────────────
// Standard BIP-32 Wallet Node
// ─────────────────────────────────────────────

#[derive(Clone)]
pub struct StandardWalletNode {
    /// 32-byte secp256k1 private key.
    pub private_key: [u8; 32],

    /// 32-byte BIP-32 chain code.
    pub chain_code: [u8; 32],

    /// Compressed SEC1 public key (33 bytes).
    pub public_key: [u8; 33],

    /// BIP-32 depth.
    pub depth: u8,

    /// Parent fingerprint.
    pub parent_fingerprint: [u8; 4],

    /// Child number at this node.
    pub child_number: u32,

    /// Canonical derivation path.
    pub path: String,
}

impl std::fmt::Debug for StandardWalletNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StandardWalletNode")
            .field("public_key", &hex::encode(self.public_key))
            .field("depth", &self.depth)
            .field("parent_fingerprint", &hex::encode(self.parent_fingerprint))
            .field("child_number", &self.child_number)
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

// ─────────────────────────────────────────────
// BIP-39 Handler
// ─────────────────────────────────────────────

pub struct BIP39Handler;

impl BIP39Handler {
    pub fn detect_language(
        phrase: &str,
    ) -> Result<BIP39Language, BIP39Error> {
        let mut detected = None;

        for language in BIP39Language::all() {
            if Mnemonic::parse_in(language.to_bip39_language(), phrase).is_ok() {
                if detected.is_some() {
                    return Err(BIP39Error::InvalidLanguage);
                }

                detected = Some(language);
            }
        }

        detected.ok_or_else(|| {
            BIP39Error::InvalidMnemonic(
                "Could not detect a valid BIP-39 language".into(),
            )
        })
    }

    pub fn detect_language_opt(
        phrase: &str,
    ) -> Option<BIP39Language> {
        Self::detect_language(phrase).ok()
    }

    /// Return the exact standard 64-byte BIP-39 seed.
    pub fn bip39_seed(
        phrase: &str,
        language: BIP39Language,
        passphrase: Option<&str>,
    ) -> Result<[u8; 64], BIP39Error> {
        let mnemonic = Mnemonic::parse_in(
            language.to_bip39_language(),
            phrase,
        )
        .map_err(|e| BIP39Error::InvalidMnemonic(e.to_string()))?;

        Ok(mnemonic.to_seed(passphrase.unwrap_or("")))
    }

    /// Preserve the existing 32-byte QTM conditioning behavior.
    ///
    /// This is deliberately separate from the standard BIP-39 seed.
    pub fn mnemonic_entropy(
        phrase: &str,
        language: BIP39Language,
        passphrase: Option<&str>,
    ) -> Result<[u8; 32], BIP39Error> {
        let seed = Self::bip39_seed(phrase, language, passphrase)?;
        Ok(*blake3::hash(&seed).as_bytes())
    }

    /// Produce both the original BIP-39 seed and QTM conditioning value.
    pub fn material(
        phrase: &str,
        language: BIP39Language,
        passphrase: Option<&str>,
    ) -> Result<Bip39Material, BIP39Error> {
        let mnemonic = Mnemonic::parse_in(
            language.to_bip39_language(),
            phrase,
        )
        .map_err(|e| BIP39Error::InvalidMnemonic(e.to_string()))?;

        let seed = mnemonic.to_seed(passphrase.unwrap_or(""));
        let perm_entropy = *blake3::hash(&seed).as_bytes();

        let indices = if mnemonic.to_entropy().len() == 16 {
            Some(Self::mnemonic_indices(phrase, language)?)
        } else {
            None
        };

        Ok(Bip39Material {
            seed,
            perm_entropy,
            mnemonic_indices: indices,
        })
    }

    /// Extract the exact 12 BIP-39 word indices.
    ///
    /// This preserves the original 12-position QTM coordinate behavior.
    pub fn mnemonic_indices(
        phrase: &str,
        language: BIP39Language,
    ) -> Result<[u16; 12], BIP39Error> {
        let mnemonic = Mnemonic::parse_in(
            language.to_bip39_language(),
            phrase,
        )
        .map_err(|e| BIP39Error::InvalidMnemonic(e.to_string()))?;

        let entropy = mnemonic.to_entropy();

        if entropy.len() != 16 {
            let word_count = mnemonic.word_count();

            return Err(BIP39Error::UnsupportedWordCount(word_count));
        }

        let checksum_hash = Sha256::digest(&entropy);
        let mut bits = [0u8; 17];

        bits[..16].copy_from_slice(&entropy);
        bits[16] = checksum_hash[0] & 0xf0;

        let mut indices = [0u16; 12];

        for position in 0..12 {
            let start_bit = position * 11;
            let mut value = 0u16;

            for bit_offset in 0..11 {
                let absolute_bit = start_bit + bit_offset;
                let byte_index = absolute_bit / 8;
                let bit_index = 7 - (absolute_bit % 8);
                let bit = (bits[byte_index] >> bit_index) & 1;

                value = (value << 1) | bit as u16;
            }

            if value >= 2048 {
                return Err(BIP39Error::InvalidMnemonic(
                    "BIP-39 index outside 2048-word domain".into(),
                ));
            }

            indices[position] = value;
        }

        Ok(indices)
    }
}

// ─────────────────────────────────────────────
// BIP-32 / Standard Wallet Derivation
// ─────────────────────────────────────────────

pub struct StandardWallet;

impl StandardWallet {
    /// BIP-32 master node:
    ///
    /// I = HMAC-SHA512(key = "Bitcoin seed", data = BIP-39 seed)
    ///
    /// IL = master private key
    /// IR = master chain code
    pub fn master_key(
        seed: &[u8; 64],
    ) -> Result<StandardWalletNode, BIP39Error> {
        let secp = Secp256k1::new();

        let master = Xpriv::new_master(NetworkKind::Main, seed)
            .map_err(|e| BIP39Error::Derivation(e.to_string()))?;

        Ok(Self::node_from_xpriv(
            &master,
            &secp,
            "m".to_string(),
        ))
    }

    /// Derive a standard BIP-32 path from the master node.
    ///
    /// Examples:
    /// m/44'/0'/0'/0/0
    /// m/49'/0'/0'/0/0
    /// m/84'/0'/0'/0/0
    /// m/44'/60'/0'/0/0
    pub fn derive_path(
        seed: &[u8; 64],
        path: &str,
    ) -> Result<StandardWalletNode, BIP39Error> {
        let derivation_path = DerivationPath::from_str(path)
            .map_err(|e| {
                BIP39Error::InvalidDerivationPath(e.to_string())
            })?;

        let secp = Secp256k1::new();

        let master = Xpriv::new_master(NetworkKind::Main, seed)
            .map_err(|e| BIP39Error::Derivation(e.to_string()))?;

        let child = master
            .derive_priv(&secp, &derivation_path)
            .map_err(|e| BIP39Error::Derivation(e.to_string()))?;

        Ok(Self::node_from_xpriv(
            &child,
            &secp,
            derivation_path.to_string(),
        ))
    }

    /// Derive a child from an existing extended private node.
    pub fn derive_child(
        parent: &StandardWalletNode,
        child_number: u32,
        hardened: bool,
    ) -> Result<StandardWalletNode, BIP39Error> {
        let secp = Secp256k1::new();

        let parent_xpriv = Self::xpriv_from_node(parent)?;

        let child = if hardened {
            bitcoin::bip32::ChildNumber::from_hardened_idx(child_number)
        } else {
            bitcoin::bip32::ChildNumber::from_normal_idx(child_number)
        }
        .map_err(|e| BIP39Error::Derivation(e.to_string()))?;

        let child_xpriv = parent_xpriv
            .derive_priv(&secp, &[child].into())
            .map_err(|e| BIP39Error::Derivation(e.to_string()))?;

        let path = if parent.path == "m" {
            format!(
                "m/{}{}",
                child_number,
                if hardened { "'" } else { "" }
            )
        } else {
            format!(
                "{}/{}{}",
                parent.path,
                child_number,
                if hardened { "'" } else { "" }
            )
        };

        Ok(Self::node_from_xpriv(
            &child_xpriv,
            &secp,
            path,
        ))
    }

    fn node_from_xpriv(
        xpriv: &Xpriv,
        secp: &Secp256k1<bitcoin::secp256k1::All>,
        path: String,
    ) -> StandardWalletNode {
        let xpub = Xpub::from_priv(secp, xpriv);

        StandardWalletNode {
            private_key: xpriv.private_key.secret_bytes(),
            chain_code: xpriv.chain_code.to_bytes(),
            public_key: xpub.public_key.serialize(),
            depth: xpriv.depth,
            parent_fingerprint: xpriv.parent_fingerprint.to_bytes(),
            child_number: xpriv.child_number.into(),
            path,
        }
    }

    fn xpriv_from_node(
        node: &StandardWalletNode,
    ) -> Result<Xpriv, BIP39Error> {
        let private_key = bitcoin::secp256k1::SecretKey::from_slice(
            &node.private_key,
        )
        .map_err(|e| BIP39Error::Derivation(e.to_string()))?;

        let chain_code = bitcoin::bip32::ChainCode::from_bytes(
            node.chain_code,
        );

        let child_number = bitcoin::bip32::ChildNumber::from(
            node.child_number,
        );

        Ok(Xpriv {
            network: NetworkKind::Main,
            depth: node.depth,
            parent_fingerprint:
                bitcoin::bip32::Fingerprint::from(node.parent_fingerprint),
            child_number,
            private_key,
            chain_code,
        })
    }
}

// ─────────────────────────────────────────────
// Seed Source
// ─────────────────────────────────────────────

#[derive(Debug, Clone)]
pub enum SeedSource {
    BIP39 {
        phrase: String,
        language: BIP39Language,
        passphrase: Option<String>,
    },

    Raw(Vec<u8>),

    Custom(Vec<u8>),
}

// ─────────────────────────────────────────────
// Purpose / QTM PERM
// ─────────────────────────────────────────────

pub struct Purpose;

impl Purpose {
    /// Existing QTM QuantPerm construction.
    ///
    /// The PERM coordinate and conditioning behavior are preserved.
    pub fn quantperm_seed(
        input: SeedSource,
    ) -> Result<QuantPerm, String> {
        match input {
            SeedSource::BIP39 {
                phrase,
                language,
                passphrase,
            } => {
                let material = BIP39Handler::material(
                    &phrase,
                    language,
                    passphrase.as_deref(),
                )
                .map_err(|e| e.to_string())?;

                let indices = material.mnemonic_indices.ok_or_else(|| {
                    "QTM PERM mnemonic coordinate requires 12 words".to_string()
                })?;

                let perm = Self::perm_from_indices(
                    &indices,
                    &material.perm_entropy,
                );

                Ok(QuantPerm::new(perm))
            }

            SeedSource::Raw(data) => {
                let entropy = Self::validate_entropy(&data)?;
                let indices = Self::derive_raw_indices(&entropy);
                let perm = Self::perm_from_indices(&indices, &entropy);

                Ok(QuantPerm::new(perm))
            }

            SeedSource::Custom(data) => {
                let entropy = Self::hash_to_entropy(&data);
                let indices = Self::derive_raw_indices(&entropy);
                let perm = Self::perm_from_indices(&indices, &entropy);

                Ok(QuantPerm::new(perm))
            }
        }
    }

    /// Return the standard BIP-39 seed without altering it for PERM.
    pub fn bip39_seed(
        phrase: &str,
        language: BIP39Language,
        passphrase: Option<&str>,
    ) -> Result<[u8; 64], String> {
        BIP39Handler::bip39_seed(
            phrase,
            language,
            passphrase,
        )
        .map_err(|e| e.to_string())
    }

    /// Generate the standard BIP-32 master node.
    pub fn master_key(
        phrase: &str,
        language: BIP39Language,
        passphrase: Option<&str>,
    ) -> Result<StandardWalletNode, String> {
        let seed = Self::bip39_seed(
            phrase,
            language,
            passphrase,
        )?;

        StandardWallet::master_key(&seed)
            .map_err(|e| e.to_string())
    }

    /// Derive a standard wallet node using a complete path.
    pub fn derive_wallet_path(
        phrase: &str,
        language: BIP39Language,
        passphrase: Option<&str>,
        path: &str,
    ) -> Result<StandardWalletNode, String> {
        let seed = Self::bip39_seed(
            phrase,
            language,
            passphrase,
        )?;

        StandardWallet::derive_path(&seed, path)
            .map_err(|e| e.to_string())
    }

    fn validate_entropy(
        data: &[u8],
    ) -> Result<[u8; 32], String> {
        if data.len() != 32 {
            return Err(format!(
                "Entropy must be 32 bytes (got {})",
                data.len()
            ));
        }

        let mut out = [0u8; 32];
        out.copy_from_slice(data);
        Ok(out)
    }

    fn hash_to_entropy(data: &[u8]) -> [u8; 32] {
        *blake3::hash(data).as_bytes()
    }

    /// Existing PERM construction remains unchanged.
    fn perm_from_indices(
        indices: &[u16; 12],
        entropy: &[u8; 32],
    ) -> Perm {
        Perm::genesis_construct(indices, entropy)
            .expect("Valid deterministic PERM construction")
    }

    /// Existing Raw/Custom coordinate derivation remains unchanged.
    fn derive_raw_indices(
        entropy: &[u8; 32],
    ) -> [u16; 12] {
        let mut indices = [0u16; 12];

        let mut hasher = blake3::Hasher::new();
        hasher.update(b"PERM::RAW_INDICES::V1");
        hasher.update(entropy);

        let hash = hasher.finalize();
        let bytes = hash.as_bytes();

        for i in 0..12 {
            let val =
                ((bytes[i * 2] as u16) << 8)
                | bytes[i * 2 + 1] as u16;

            indices[i] = val % 2048;
        }

        indices
    }
}

// ─────────────────────────────────────────────
// Builder
// ─────────────────────────────────────────────

pub struct QuantPermBuilder {
    source: Option<SeedSource>,
}

impl QuantPermBuilder {
    pub fn new() -> Self {
        Self { source: None }
    }

    /// Existing convenience constructor.
    ///
    /// Invalid or ambiguous phrases are rejected during build.
    pub fn from_mnemonic(
        phrase: impl Into<String>,
    ) -> Self {
        let phrase = phrase.into();

        let language = BIP39Handler::detect_language_opt(&phrase)
            .unwrap_or(BIP39Language::English);

        Self {
            source: Some(SeedSource::BIP39 {
                phrase,
                language,
                passphrase: None,
            }),
        }
    }

    /// Strict constructor that reports language detection errors.
    pub fn try_from_mnemonic(
        phrase: impl Into<String>,
    ) -> Result<Self, BIP39Error> {
        let phrase = phrase.into();
        let language = BIP39Handler::detect_language(&phrase)?;

        Ok(Self {
            source: Some(SeedSource::BIP39 {
                phrase,
                language,
                passphrase: None,
            }),
        })
    }

    /// Construct with an explicitly selected language and passphrase.
    pub fn from_mnemonic_with_options(
        phrase: impl Into<String>,
        language: BIP39Language,
        passphrase: Option<String>,
    ) -> Self {
        Self {
            source: Some(SeedSource::BIP39 {
                phrase: phrase.into(),
                language,
                passphrase,
            }),
        }
    }

    pub fn from_entropy(entropy: [u8; 32]) -> Self {
        Self {
            source: Some(SeedSource::Raw(entropy.to_vec())),
        }
    }

    pub fn from_custom(data: Vec<u8>) -> Self {
        Self {
            source: Some(SeedSource::Custom(data)),
        }
    }

    pub fn quantperm_from_perm(
        perm: &Perm,
    ) -> Result<QuantPerm, String> {
        Ok(QuantPerm::new(*perm))
    }

    pub fn build(self) -> Result<QuantPerm, String> {
        let source = self.source.ok_or("Missing seed")?;
        Purpose::quantperm_seed(source)
    }
}

impl Default for QuantPermBuilder {
    fn default() -> Self {
        Self::new()
    }
}
