// src/qp44.rs

use qtm_graph::graph::frame::Depth;
use quantom_value::{QuantPerm, Heritage};
use crate::purpose::{Purpose as SeedPurpose,SeedSource,
    StandardWallet,
    StandardWalletNode,
};
use crate::protocolvalue::Qtm;
use crate::pathsregistry::{CoinType, Purpose, WalletOutput,
    PURPOSE_44,
    HARDENED_OFFSET,
};


#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TotalMass {
    pub purpose: u128,
    pub coin: u128,
    pub account: u128,
    pub change: u128,
    pub external: u128,
}
// ─────────────────────────────────────────────
// 🔹 Internal HD State Output (FOR FORENSICS)
// ─────────────────────────────────────────────
#[repr(C)]
pub enum Flow {
    /// External mass entering the manifold.
    Receive,
    /// Internal network decay.
    Change(u128),
}

#[repr(C)]
pub struct QP44Event {
    pub heritage: Heritage,
    pub qtm: Qtm,
    pub depth: Depth,
}

#[repr(C)]
pub struct PQ44Object {
    pub manifold: QuantPerm,
    pub coin: u128,
}

#[repr(C)]
pub struct PQ44Event {
    pub heritage: Heritage,
    pub qtm: Qtm,
    pub depth: Depth,
}

pub struct Memorize {
    pub heritage: Heritage,
}
// ─────────────────────────────────────────────
// 🔹 Stateful Wallet Engine
// ─────────────────────────────────────────────

pub struct QP44Object {
    pub manifold: QuantPerm,
    pub coin: u128,
}

impl Flow {
    pub fn stream(
        self,
        heritage: &Heritage,
    ) -> (u128, u128) {
        match self {
            Self::Receive => (
                heritage.state.activations() as u128,
                0,
            ),

            Self::Change(delta) => (
                0,
                delta,
            ),
        }
    }
}

impl TotalMass {
    pub fn new(
        purpose: u128,
        coin: u128,
        account: u128,
        change: u128,
        external: u128,
    ) -> Self {
        Self {
            purpose,
            coin,
            account,
            change,
            external,
        }
    }

    pub fn deep(&self, manifold: &QuantPerm) -> Depth {
        let mut depth = Depth::new("qp44/wallet");

        depth.insert(
            "purpose",
            0,
            manifold.retain(
                self.purpose.saturating_add(HARDENED_OFFSET),
                manifold.dimension(),
            ),
        );

        depth.insert(
            "coin",
            1,
            manifold.retain(
                self.coin.saturating_add(HARDENED_OFFSET),
                manifold.dimension(),
            ),
        );

        depth.insert(
            "account",
            2,
            manifold.retain(
                self.account.saturating_add(HARDENED_OFFSET),
                manifold.dimension(),
            ),
        );

        depth.insert(
            "change",
            3,
            manifold.retain(
                self.change,
                manifold.dimension(),
            ),
        );

        depth.insert(
            "external",
            4,
            manifold.retain(
                self.external,
                manifold.dimension(),
            ),
        );

        depth
    }

    pub fn from_memorized(
        purpose: u128,
        coin: u128,
        account: u128,
        change: u128,
        external: u128,
    ) -> Self {
        Self {
            purpose,
            coin,
            account,
            change,
            external,
        }
    }

    pub fn memorize(&self) -> u128 {
        self.purpose
            .saturating_sub(HARDENED_OFFSET)
            .saturating_add(
                self.coin.saturating_sub(HARDENED_OFFSET),
            )
            .saturating_add(
                self.account.saturating_sub(HARDENED_OFFSET),
            )
            .saturating_add(self.change)
            .saturating_add(self.external)
    }
}

impl QP44Object {
    pub fn from_quantperm(
        manifold: QuantPerm,
        coin: u128,
    ) -> Self {
        Self { manifold, coin }
    }

    pub fn realize(self) -> QP44Event {
        let manifold = self.manifold;
        let external = manifold.activations();

        let total_mass = TotalMass::new(
            PURPOSE_44,
            self.coin,
            0,
            0,
            external as u128,
        );

        let depth = total_mass.deep(&manifold);

        let qp = crate::protocol_id::QuantumId.quantum_seed(
            crate::economic_gate::verify_balance(0, 0)
                .expect("Economic gate failed"),
        );

        let heritage = qtm_graph::graph::frame::Direction::transit(
            manifold,
            &depth,
            Some(&qp),
        );

        let event_map = qtm_graph::graph::frame::EventMap::now(
            heritage,
            qtm_graph::graph::scale::Scale::Global,
        );

        let mut dashboard = qtm_graph::Dashboard::new();
        dashboard.journey(&event_map);

        let qtm = Qtm::commit(
            &event_map.heritage().state,
            event_map.net_work(),
        );

        let heritage = event_map.heritage;

        QP44Event {
            heritage,
            qtm,
            depth,
        }
    }

    pub fn next_receive(self) -> QP44Event {
        self.realize()
    }

    pub fn next_change(self) -> QP44Event {
        self.realize()
    }

    pub fn into_manifold(self) -> QuantPerm {
        self.manifold
    }
}


    impl QP44Event {

        pub fn memorize(
            self,
            flow: Flow,
        ) -> QP44Event {
    
            let heritage =
                self.heritage;
    
            
    
            let (account, change) =
                flow.stream(&heritage);

            let coin = heritage.state.retained_mass();


            let manifold =
                heritage.state;
    
            let mass =
                TotalMass::from_memorized(
                    PURPOSE_44,
                    coin,
                    account,
                    change,
                    manifold.activations() as u128,
                )
                .memorize();
    
            QP44Object {
                manifold,
                coin: mass,
            }
            .realize()
        }
    }


     
    // MODEL NETWORK
// network object

impl PQ44Event {
    #[inline(always)]
    pub fn into_object(self) -> PQ44Object {
        PQ44Object {
            manifold: self.heritage.state,
            coin: self.heritage.transition.net_work,
        }
    }

    #[inline(always)]
    pub fn balance(
        heritage: Heritage,
        qtm: &Qtm,
        depth: Depth,
    ) -> PQ44Event {
        let committed = Qtm::commit(
            &heritage.state,
            heritage.transition.net_work,
        );

        assert_eq!(
            qtm.coordinate,
            committed.coordinate,
            "coordinate mismatch",
        );

        assert_eq!(
            qtm.commitment,
            committed.commitment,
            "commitment mismatch",
        );

        let heritage =
            qtm_graph::graph::frame::Direction::exile(
                heritage.state,
            );

        let qtm = Qtm::commit(
            &heritage.state,
            heritage.transition.net_work,
        );

        PQ44Event {
            heritage,
            qtm,
            depth,
        }
    }

    pub fn balance_until(
        mut heritage: Heritage,
        qtm: &Qtm,
        depth: Depth,
        activation: u64,
    ) -> PQ44Event {
        let committed = Qtm::commit(
            &heritage.state,
            heritage.transition.net_work,
        );

        assert_eq!(
            qtm.coordinate,
            committed.coordinate,
            "coordinate mismatch",
        );

        assert_eq!(
            qtm.commitment,
            committed.commitment,
            "commitment mismatch",
        );

        while heritage.state.activations() > activation {
            heritage =
                qtm_graph::graph::frame::Direction::exile(
                    heritage.state,
                );
        }

        let qtm = Qtm::commit(
            &heritage.state,
            heritage.transition.net_work,
        );

        PQ44Event {
            heritage,
            qtm,
            depth,
        }
    }
}
    


    
//Model 1 — Physical Manifold Model

//This is the invariant physics layer.

//Its job is only to answer:

//Where am I?
//How much structure exists?
//How much resistance exists?
//How much work occurred?

//Pipeline:

//PERM
//  ↓
//Euclid
//  ↓
//BiasMirror
//  ↓
//Gravity
//  ↓
//QuantPerm
// ─────────────────────────────────────────────
// 🔹 Wallet Request (SDK)
// ─────────────────────────────────────────────

pub struct WalletRequest {
    pub seed: SeedSource,
    pub purpose: Purpose,
    pub coins: Vec<CoinType>,
    pub account: u32,
    pub index: u32,
}

//Model 5
//this code is not a ledger model and not an account model.

//It is a wal_let projection engine that converts deterministic state transitions into
// commitment-coordinate pairs, which are then consumed by the higher Economic/Structure layers
// ─────────────────────────────────────────────
// 🔹 QP44 SDK Engine
// ─────────────────────────────────────────────

pub struct QP44;

impl QP44 {
    pub fn derive_wallet(
        request: WalletRequest,
    ) -> Result<Vec<WalletOutput>, String> {
        let mut outputs = Vec::new();

        for coin in &request.coins {
            // 🔹 Base manifold from seed
            let base = SeedPurpose::quantperm_seed(request.seed.clone())?;

            // 🔹 Stateful driver
            let wallet = QP44Object::from_quantperm(base, coin.retained_mass());

            // 🔹 Perform transition (THIS produces real state)
            let result = wallet.next_receive();


            // 🔥 CRITICAL: commit using POST-TRANSITION manifold
            let qtm = result.qtm;
            
            outputs.push(WalletOutput {
                coin: *coin,
                coordinate: qtm.coordinate,
                commitment: qtm.commitment,  // ✅ economic binding
            });
        }

        Ok(outputs)
    }




    /// Derive standard BIP-32 wallet nodes from a BIP-39 mnemonic.
    ///
    /// Each requested coin receives its own BIP-44-style derivation path:
    ///
    /// m / purpose' / coin_type' / account' / 0 / address_index
    ///
    /// The original 64-byte BIP-39 seed is passed directly to
    /// StandardWallet::derive_path().
    ///
    /// This function does not construct or modify QuantPerm state.
    pub fn derive_wallet_bip(
        request: WalletRequest,
    ) -> Result<Vec<StandardWalletNode>, String> {
        let mut outputs = Vec::with_capacity(request.coins.len());

        if request.coins.is_empty() {
            return Ok(outputs);
        }

        // Standard BIP-44 purpose, coin type and account are hardened.
        // The address index is a normal child index.
        const MAX_CHILD_INDEX: u32 = 0x7fff_ffff;

        let purpose = request.purpose.value();

        if purpose > MAX_CHILD_INDEX as u128 {
            return Err(
                "BIP purpose exceeds the valid hardened index range".into()
            );
        }

        if request.account > MAX_CHILD_INDEX {
            return Err(
                "BIP account exceeds the valid hardened index range".into()
            );
        }

        if request.index > MAX_CHILD_INDEX {
            return Err(
                "BIP address index exceeds the valid normal index range".into()
            );
        }

        // Obtain the original standard 64-byte BIP-39 seed.
        //
        // Raw and Custom SeedSource values are deliberately rejected:
        // they are QTM seed inputs, not BIP-39 mnemonic material.
        let seed = match &request.seed {
            SeedSource::BIP39 {
                phrase,
                language,
                passphrase,
            } => {
                SeedPurpose::bip39_seed(
                    phrase,
                    *language,
                    passphrase.as_deref(),
                )?
            }

            SeedSource::Raw(_) => {
                return Err(
                    "Standard BIP wallet derivation requires a BIP-39 mnemonic; Raw seed supplied".into()
                );
            }

            SeedSource::Custom(_) => {
                return Err(
                    "Standard BIP wallet derivation requires a BIP-39 mnemonic; Custom seed supplied".into()
                );
            }
        };

        // Derive one independent standard wallet node per coin.
        for coin in &request.coins {
            // StandardWalletNode uses secp256k1.
            // Solana's standard wallet derivation requires an
            // Ed25519-compatible derivation implementation.
            if *coin == CoinType::Solana {
                return Err(
                    "Solana cannot be derived using StandardWalletNode: an Ed25519 wallet derivation pipeline is required".into()
                );
            }

            let coin_type = coin.retained_mass();

            // BIP-44-style path:
            //
            // m / purpose' / coin_type' / account' / change / index
            //
            // Change is set to 0 (external/receiving chain).
            let path = format!(
                "m/{}'/{}'/{}'/0/{}",
                purpose,
                coin_type,
                request.account,
                request.index,
            );

            // Standard BIP-32 derivation.
            // Returns the private key, chain code, compressed public key,
            // depth, parent fingerprint, child number and canonical path.
            let node = StandardWallet::derive_path(
                &seed,
                &path,
            )
            .map_err(|e| e.to_string())?;

            outputs.push(node);
        }

        Ok(outputs)
    }
}