use std::{
    collections::BTreeMap,
    fs,
    io,
    path::{Path, PathBuf},
};
use quantom_value::{
    Perm,
    QuantPerm,
    Heritage,
    TransitionHeritage,
    Retain,
};

use qtm_graph::graph::frame::Depth;
use crate::qp44::Flow;
use crate::protocolvalue::Qtm;
use crate::qp44::{
    QP44Object,
    QP44Event,
    PQ44Event,
};

pub trait HeritageEvent {
    fn heritage(&self) -> &Heritage;
    fn qtm(&self) -> &Qtm;
    fn depth(&self) -> &Depth;
}

impl HeritageEvent for QP44Event {
    fn heritage(&self) -> &Heritage {
        &self.heritage
    }

    fn qtm(&self) -> &Qtm {
        &self.qtm
    }

    fn depth(&self) -> &Depth {
        &self.depth
    }
}

impl HeritageEvent for PQ44Event {
    fn heritage(&self) -> &Heritage {
        &self.heritage
    }

    fn qtm(&self) -> &Qtm {
        &self.qtm
    }

    fn depth(&self) -> &Depth {
        &self.depth
    }
}

pub fn persist_heritage<E>(
    substrate: &Path,
    event: &E,
)
where
    E: HeritageEvent,
{
    let heritage = event.heritage();
    let qtm = event.qtm();
    let depth = event.depth();

    let path = substrate_root().join(substrate);

    fs::create_dir_all(&path)
        .expect("failed to create substrate heritage path");

    let write = |name: &str, value: String| {
        fs::write(path.join(name), value)
            .unwrap_or_else(|error| {
                panic!("failed to persist {}: {}", name, error)
            });
    };

    write(
        "manifold.dimension",
        heritage.state.dimension().to_string(),
    );
    write(
        "manifold.structural_value",
        heritage.state.structural_value().to_string(),
    );
    write(
        "manifold.activations",
        heritage.state.activations().to_string(),
    );
    write(
        "manifold.retained_mass",
        heritage.state.retained_mass().to_string(),
    );

    write(
        "transition.mirror",
        hex::encode(heritage.transition.mirror_bytes),
    );
    write(
        "transition.tau",
        heritage.transition.tau.to_string(),
    );
    write(
        "transition.delta",
        heritage.transition.delta.to_string(),
    );
    write(
        "transition.gross_work",
        heritage.transition.gross_work.to_string(),
    );
    write(
        "transition.net_work",
        heritage.transition.net_work.to_string(),
    );

    write(
        "qtm.commitment",
        hex::encode(qtm.commitment),
    );
    write(
        "qtm.coordinate",
        hex::encode(qtm.coordinate),
    );
    write(
        "qtm.network",
        qtm.net_work.to_string(),
    );
    write(
        "qtm.sigma",
        qtm.sigma.to_string(),
    );

    write("depth.path", depth.path().to_string());

    let mut entries = depth
        .objects()
        .map(|(position, identifier, retain)| {
            format!(
                "{}\t{}\t{}\t{}",
                position,
                hex::encode(identifier.as_bytes()),
                retain.mass,
                retain.from,
            )
        })
        .collect::<Vec<_>>();

    entries.sort_by_key(|entry| {
        entry
            .split('\t')
            .next()
            .and_then(|position| position.parse::<usize>().ok())
            .unwrap_or(usize::MAX)
    });

    write("depth.objects", entries.join("\n"));
}


pub fn load_depth(
    path: &Path,
) -> io::Result<Depth> {
    let depth_path = fs::read_to_string(
        path.join("depth.path"),
    )?;

    let mut depth = Depth::new(
        depth_path.trim_end_matches('\n').to_string(),
    );

    let contents = fs::read_to_string(
        path.join("depth.objects"),
    )?;

    for (line_number, line) in contents.lines().enumerate() {
        let fields = line.split('\t').collect::<Vec<_>>();

        if fields.len() != 4 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "invalid depth.objects entry at line {}",
                    line_number + 1,
                ),
            ));
        }

        let position = fields[0].parse::<usize>().map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "invalid depth position at line {}: {error}",
                    line_number + 1,
                ),
            )
        })?;

        let identifier_bytes = hex::decode(fields[1]).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "invalid depth identifier at line {}: {error}",
                    line_number + 1,
                ),
            )
        })?;

        let identifier = String::from_utf8(identifier_bytes).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "depth identifier is not UTF-8 at line {}: {error}",
                    line_number + 1,
                ),
            )
        })?;

        let mass = fields[2].parse::<u128>().map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "invalid retained mass at line {}: {error}",
                    line_number + 1,
                ),
            )
        })?;

        let from = fields[3].parse::<u64>().map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "invalid retained source dimension at line {}: {error}",
                    line_number + 1,
                ),
            )
        })?;

        depth.insert(
            identifier,
            position,
            Retain { mass, from },
        );
    }

    Ok(depth)
}


pub fn substrate_root() -> PathBuf {
    let home = std::env::var("HOME")
        .expect("HOME not set");

    PathBuf::from(home)
        .join(".qp")
        .join("substrates")
}



pub fn qtm_create(
    name: String,
    indices: Option<String>,
    entropy: Option<String>,
) {
    // --------------------------------------------------
    // Root Namespace
    // --------------------------------------------------

    let root = substrate_root();
    let path = root.join(&name);

    // --------------------------------------------------
    // Existing Substrate Check
    // --------------------------------------------------

    if path.exists() {
        println!("⚠️ substrate already exists: {}", name);
        return;
    }

    // --------------------------------------------------
    // Create Namespace
    // --------------------------------------------------

    fs::create_dir_all(&path)
        .expect("failed to create substrate");

    fs::create_dir_all(path.join("events"))
        .expect("failed to create substrate events path");

    // --------------------------------------------------
    // Domain Indices
    // --------------------------------------------------

    let domain_indices: [u16; Perm::NUM_INDICES] = match indices {
        Some(raw) => {
            let parsed: Vec<u16> = raw
                .split(',')
                .map(|v| {
                    v.trim()
                        .parse::<u16>()
                        .expect("invalid domain index")
                })
                .collect();

            if parsed.len() != Perm::NUM_INDICES {
                panic!(
                    "expected {} indices",
                    Perm::NUM_INDICES
                );
            }

            parsed
                .try_into()
                .expect("failed to convert indices")
        }

        None => [0u16; Perm::NUM_INDICES],
    };

    // --------------------------------------------------
    // Entropy Surface
    // --------------------------------------------------

    let entropy_surface = entropy.unwrap_or_else(|| name.clone());

    // --------------------------------------------------
    // PERM Genesis
    // --------------------------------------------------

    let perm = Perm::genesis_construct(
        &domain_indices,
        entropy_surface.as_bytes(),
    )
    .expect("failed to construct PERM");

    // --------------------------------------------------
    // QuantPerm Manifold
    // --------------------------------------------------

    let manifold = QuantPerm::new(perm);

    // --------------------------------------------------
    // Initial Commitment
    // --------------------------------------------------

    let qtm = Qtm::commit(&manifold, 0);

    // --------------------------------------------------
    // Persist Surfaces
    // --------------------------------------------------

    fs::write(
        path.join("perm.dimension"),
        perm.dimension().to_string(),
    )
    .expect("failed to write perm");

    fs::write(
        path.join("perm.indices"),
        domain_indices
            .iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join(","),
    )
    .expect("failed to write indices");

    fs::write(
        path.join("perm.entropy"),
        entropy_surface.as_bytes(),
    )
    .expect("failed to write entropy");

    fs::write(path.join("activation"), "0")
        .expect("failed to initialize substrate activation");

    fs::write(
        path.join("qtm.commitment"),
        hex::encode(qtm.commitment),
    )
    .expect("failed to write commitment");

    fs::write(
        path.join("qtm.coordinate"),
        hex::encode(qtm.coordinate),
    )
    .expect("failed to write coordinate");

    fs::write(
        path.join("qtm.network"),
        qtm.net_work.to_string(),
    )
    .expect("failed to write network");

    fs::write(
        path.join("qtm.sigma"),
        qtm.sigma.to_string(),
    )
    .expect("failed to write sigma");

    // --------------------------------------------------
    // Observer Output
    // --------------------------------------------------

    println!();
    println!("✅ substrate created");
    println!();

    println!("🌌 namespace:");
    println!("{}", path.display());

    println!();

    println!("🔹 indices:");
    println!(
        "{}",
        domain_indices
            .iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join(",")
    );

    println!();

    println!("🔹 entropy:");
    println!("{}", entropy_surface);

    println!();

    println!("🔹 PERM dimension:");
    println!("{}", perm.dimension());

    println!();

    println!("🔹 commitment:");
    println!("qp{}", hex::encode(qtm.commitment));

    println!();

    println!("🔹 coordinate:");
    println!("0x{}", hex::encode(qtm.coordinate));

    println!();

    println!("🔹 sigma:");
    println!("{}", qtm.sigma);

    println!();

    println!("🔹 network:");
    println!("{}", qtm.net_work);

    println!();
}


// --------------------------------------------------
// Activation Persistence
// --------------------------------------------------

fn activation_path(substrate: &str) -> PathBuf {
    substrate_root()
        .join(substrate)
        .join("activation")
}

pub fn load_activation(substrate: &str) -> u64 {
    fs::read_to_string(activation_path(substrate))
        .expect("missing substrate activation")
        .trim()
        .parse::<u64>()
        .expect("invalid substrate activation")
}

fn persist_activation(substrate: &str, activation: u64) {
    let path = activation_path(substrate);
    let temporary = path.with_extension("tmp");

    fs::write(&temporary, activation.to_string())
        .expect("failed to write substrate activation");

    fs::rename(&temporary, &path)
        .expect("failed to commit substrate activation");
}


 // --------------------------------------------------
 // Event Budget Persistence
 // --------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventBudget {
    pub min_events: u64,
    pub max_events: u64,
}

impl EventBudget {
    pub fn validate(&self) -> std::io::Result<()> {
        if self.max_events == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "max_events must be at least 1",
            ));
        }

        if self.min_events > self.max_events {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "min_events cannot exceed max_events",
            ));
        }

        Ok(())
    }
}

/// Canonical persistent budget location:
/// <substrate_root>/<substrate>/event/<activation>/<network>/budget
pub fn budget_path(
    substrate: &str,
    activation: u64,
    network: &str,
) -> PathBuf {
    substrate_root()
        .join(substrate)
        .join("event")
        .join(activation.to_string())
        .join(network)
        .join("budget")
}

/// Persist the event budget for one substrate activation and network.
pub fn persist_budget(
    substrate: &str,
    activation: u64,
    network: &str,
    min_events: u64,
    max_events: u64,
) -> std::io::Result<()> {
    let budget = EventBudget {
        min_events,
        max_events,
    };

    budget.validate()?;

    let path = budget_path(substrate, activation, network);
    let parent = path.parent().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "invalid budget path",
        )
    })?;

    fs::create_dir_all(parent)?;

    let temporary = parent.join(format!(
        ".budget.{}.tmp",
        std::process::id(),
    ));

    let contents = format!(
        "min_events={}\nmax_events={}\n",
        budget.min_events,
        budget.max_events,
    );

    let result = (|| -> std::io::Result<()> {
        fs::write(&temporary, contents)?;
        fs::rename(&temporary, &path)?;
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }

    result
}

/// Load the event budget for a specific substrate activation and network.
pub fn load_budget(
    substrate: &str,
    activation: u64,
    network: &str,
) -> std::io::Result<EventBudget> {
    let contents = fs::read_to_string(
        budget_path(substrate, activation, network),
    )?;

    let mut values = BTreeMap::<String, String>::new();

    for line in contents.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };

        values.insert(key.trim().to_owned(), value.trim().to_owned());
    }

    let parse_u64 = |key: &str| -> std::io::Result<u64> {
        values
            .get(key)
            .ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("missing {key}"),
                )
            })?
            .parse::<u64>()
            .map_err(|_| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("invalid {key}"),
                )
            })
    };

    let budget = EventBudget {
        min_events: parse_u64("min_events")?,
        max_events: parse_u64("max_events")?,
    };

    budget.validate()?;
    Ok(budget)
}




pub fn load_qtm(
    path: &PathBuf,
) -> Qtm {
    let read = |name: &str| {
        fs::read_to_string(path.join(name))
            .unwrap_or_else(|error| {
                panic!("failed to read {}: {}", name, error)
            })
    };

    let commitment_bytes = hex::decode(read("qtm.commitment").trim())
        .expect("invalid qtm.commitment");

    let coordinate_bytes = hex::decode(read("qtm.coordinate").trim())
        .expect("invalid qtm.coordinate");

    let commitment: [u8; 32] = commitment_bytes
        .try_into()
        .unwrap_or_else(|_| panic!("qtm.commitment must be exactly 32 bytes"));

    let coordinate: [u8; 32] = coordinate_bytes
        .try_into()
        .unwrap_or_else(|_| panic!("qtm.coordinate must be exactly 32 bytes"));

    let net_work = read("qtm.network")
        .trim()
        .parse::<u128>()
        .expect("invalid qtm.network");

    let sigma = read("qtm.sigma")
        .trim()
        .parse::<u128>()
        .expect("invalid qtm.sigma");

    Qtm {
        commitment,
        coordinate,
        net_work,
        sigma,
    }
}


pub fn load_qtm_at_activation(
    substrate: &str,
    activation:u64,
) -> Qtm {

    let heritage =
        qtm_open_manifold_until(
            substrate,
            activation,
        );

    Qtm::economy(&heritage)
}

pub fn load_latest_qtm(
    substrate: &str,
) -> Qtm {

    let heritage =
        qtm_open_manifold(
            substrate
        );

    Qtm::economy(
        &heritage
    )
}

/// Canonical payload root:
/// ~/.qp/substrates/<substrate>/event/<network>/payload
pub fn payload_path(
    substrate: &str,
    network: &str,
) -> PathBuf {
    substrate_root()
        .join(substrate)
        .join("event")
        .join(network)
        .join("payload")
}

/// Input environment owned by a transit event:
/// ~/.qp/substrates/<substrate>/events/event_<activation>_<dimension>/<network>/payload
pub fn event_payload_path(
    substrate: &str,
    activation: u64,
    dimension: u128,
    network: &str,
) -> PathBuf {
    substrate_root()
        .join(substrate)
        .join("events")
        .join(format!(
            "event_{}_{}",
            activation,
            dimension,
        ))
        .join(network)
        .join("payload")
}

/// Output environment owned by an exile event:
/// ~/.qp/substrates/<substrate>/events/exile_<activation>_<dimension>/<network>/payload
pub fn exile_payload_path(
    substrate: &str,
    activation: u64,
    dimension: u128,
    network: &str,
) -> PathBuf {
    substrate_root()
        .join(substrate)
        .join("events")
        .join(format!(
            "exile_{}_{}",
            activation,
            dimension,
        ))
        .join(network)
        .join("payload")
}

/// Persist Depth using its canonical retained object occurrences.
///
/// `Depth::objects()` joins the actual object map with protocol identifiers.
/// No retained values or identifiers are fabricated.
pub fn persist_payload_depth(
    path: &Path,
    depth: &Depth,
) -> std::io::Result<()> {
    fs::create_dir_all(path)?;

    let mut entries = depth
        .objects()
        .map(|(position, identifier, retain)| {
            format!(
                "{}\t{}\t{}\t{}",
                position,
                hex::encode(identifier.as_bytes()),
                retain.mass,
                retain.from,
            )
        })
        .collect::<Vec<_>>();

    // Depth::objects() iterates in canonical position order.
    // Keep the ordering explicit in the persisted representation.
    entries.sort_by_key(|entry| {
        entry
            .split('\t')
            .next()
            .and_then(|position| position.parse::<usize>().ok())
            .unwrap_or(usize::MAX)
    });

    write_payload_file(
        &path.join("depth.path"),
        depth.path().as_bytes(),
    )?;

    write_payload_file(
        &path.join("depth.objects"),
        entries.join("\n").as_bytes(),
    )?;

    Ok(())
}

/// Atomically replace one file within its parent directory.
fn write_payload_file(
    destination: &Path,
    contents: &[u8],
) -> std::io::Result<()> {
    let parent = destination.parent().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "payload file has no parent directory",
        )
    })?;

    fs::create_dir_all(parent)?;

    let file_name = destination
        .file_name()
        .ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "invalid payload filename",
            )
        })?
        .to_string_lossy();

    let temporary = parent.join(format!(
        ".{}.{}.tmp",
        file_name,
        std::process::id(),
    ));

    let result = (|| -> std::io::Result<()> {
        fs::write(&temporary, contents)?;
        fs::rename(&temporary, destination)?;
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }

    result
}

/// Transit persists only its input environment.
pub fn persist_event_payload(
    substrate: &str,
    activation: u64,
    dimension: u128,
    network: &str,
    input_depth: &Depth,
) -> std::io::Result<()> {
    persist_payload_depth(
        &event_payload_path(
            substrate,
            activation,
            dimension,
            network,
        ),
        input_depth,
    )
}



/// Network directory, the persistence boundary of one activation:
/// ~/.qp/substrates/<substrate>/activations/<activation>/network/<network>
pub fn network_path(
    substrate: &str,
    activation: u64,
    network: &str,
) -> PathBuf {
    substrate_root()
        .join(substrate)
        .join("activations")
        .join(activation.to_string())
        .join("network")
        .join(network)
}

/// Validate an identifier as one directory name.
fn validate_name(name: &str, message: &'static str) -> io::Result<()> {
    use std::path::Component;

    if name.is_empty()
        || Path::new(name)
            .components()
            .any(|component| {
                !matches!(component, Component::Normal(_))
            })
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            message,
        ));
    }

    Ok(())
}

/// Validate a substrate name as one directory name.
fn validate_substrate(substrate: &str) -> io::Result<()> {
    validate_name(substrate, "invalid substrate name")
}

/// Validate a network identifier as one directory name.
fn validate_network(network: &str) -> io::Result<()> {
    validate_name(network, "invalid network")
}

/// Persist the QP44 event belonging to one activation network.
pub fn persist_network_event<E: HeritageEvent>(
    substrate: &str,
    activation: u64,
    network: &str,
    event: &E,
) -> io::Result<()> {
    validate_substrate(substrate)?;
    validate_network(network)?;

    let path = network_path(
        substrate,
        activation,
        network,
    );

    fs::create_dir_all(&path)?;

    let heritage = event.heritage();
    let qtm = event.qtm();
    let depth = event.depth();

    let mut entries = depth
        .objects()
        .map(|(position, identifier, retain)| {
            format!(
                "{}\t{}\t{}\t{}",
                position,
                hex::encode(identifier.as_bytes()),
                retain.mass,
                retain.from,
            )
        })
        .collect::<Vec<_>>();

    entries.sort_by_key(|entry| {
        entry
            .split('\t')
            .next()
            .and_then(|position| position.parse::<usize>().ok())
            .unwrap_or(usize::MAX)
    });

    let persisted = [
        ("manifold.dimension", heritage.state.dimension().to_string()),
        ("manifold.structural_value", heritage.state.structural_value().to_string()),
        ("manifold.activations", heritage.state.activations().to_string()),
        ("manifold.retained_mass", heritage.state.retained_mass().to_string()),
        ("transition.mirror", hex::encode(heritage.transition.mirror_bytes)),
        ("transition.tau", heritage.transition.tau.to_string()),
        ("transition.delta", heritage.transition.delta.to_string()),
        ("transition.gross_work", heritage.transition.gross_work.to_string()),
        ("transition.net_work", heritage.transition.net_work.to_string()),
        ("qtm.commitment", hex::encode(qtm.commitment)),
        ("qtm.coordinate", hex::encode(qtm.coordinate)),
        ("qtm.network", qtm.net_work.to_string()),
        ("qtm.sigma", qtm.sigma.to_string()),
        ("depth.path", depth.path().to_string()),
        ("depth.objects", entries.join("\n")),
    ];

    for (name, value) in persisted {
        write_payload_file(
            &path.join(name),
            value.as_bytes(),
        )?;
    }

    Ok(())
}



/// WirePackets for one activation, network, and submission:
///
/// ~/.qp/substrates/<substrate>/activations/<activation>/network/<network>/wirepackets/<submission>
///
/// `submission` identifies the persisted packet file.
pub fn wirepackets_path(
    substrate: &str,
    activation: u64,
    network: &str,
    submission: u64,
) -> PathBuf {
    network_path(
        substrate,
        activation,
        network,
    )
    .join("wirepackets")
    .join(submission.to_string())
}

/// WirePackets serialized file for one submission.
///
/// ~/.qp/substrates/<substrate>/activations/<activation>/network/<network>/wirepackets/<submission>/wirepackets
pub fn wirepackets_file_path(
    substrate: &str,
    activation: u64,
    network: &str,
    submission: u64,
) -> PathBuf {
    wirepackets_path(
        substrate,
        activation,
        network,
        submission,
    )
    .join("wirepackets")
}



/// Atomically persist serialized WirePackets for one submission.
/// Submission indices are inclusive: 0..=N.
pub fn persist_wirepackets(
    substrate: &str,
    activation: u64,
    network: &str,
    submission: u64,
    packets: &[u8],
) -> io::Result<()> {
    validate_substrate(substrate)?;
    validate_network(network)?;

    let directory = wirepackets_path(
        substrate,
        activation,
        network,
        submission,
    );

    fs::create_dir_all(&directory)?;

    let path = wirepackets_file_path(
        substrate,
        activation,
        network,
        submission,
    );

    write_payload_file(&path, packets)
}

/// Load the exact persisted WirePackets for one submission.
/// Submission indices are inclusive: 0..=N.
pub fn load_wirepackets(
    substrate: &str,
    activation: u64,
    network: &str,
    submission: u64,
) -> io::Result<Vec<u8>> {
    validate_substrate(substrate)?;
    validate_network(network)?;

    let path = wirepackets_file_path(
        substrate,
        activation,
        network,
        submission,
    );

    let metadata = fs::metadata(&path)?;

    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "WirePackets submission is not a file: {}",
                path.display(),
            ),
        ));
    }

    fs::read(path)
}


#[derive(Debug, Clone)]
pub struct PersistedInput {
    pub input_index: usize,
    pub previous_output_txid: String,
    pub previous_output_vout: u32,
    pub value: u64,
    pub script_sig: Vec<u8>,
    pub witness: Vec<Vec<u8>>,
    pub sequence: u32,
}

/// Input directory belonging to one WirePacket submission:
///
/// ~/.qp/substrates/<substrate>/activations/<activation>/network/<network>/
/// wirepackets/<submission>/inputs/<input_index>
pub fn input_path(
    substrate: &str,
    activation: u64,
    network: &str,
    submission: u64,
    input_index: usize,
) -> PathBuf {
    wirepackets_path(
        substrate,
        activation,
        network,
        submission,
    )
    .join("inputs")
    .join(input_index.to_string())
}

/// VOUT directory nested behind its input:
///
/// ~/.qp/substrates/<substrate>/activations/<activation>/network/<network>/
/// wirepackets/<submission>/inputs/<input_index>/vout/<vout>
pub fn input_vout_path(
    substrate: &str,
    activation: u64,
    network: &str,
    submission: u64,
    input_index: usize,
    vout: u32,
) -> PathBuf {
    input_path(
        substrate,
        activation,
        network,
        submission,
        input_index,
    )
    .join("vout")
    .join(vout.to_string())
}

/// Persist one BitcoinPayload input behind its WirePacket submission.
///
/// Input data is persisted by input ordinal, with VOUT stored
/// independently in a directory nested behind that input.
///
/// Layout:
///
/// inputs/<input_index>/input
/// inputs/<input_index>/vout/<vout>
///
/// ScriptSig and witness items are stored as hexadecimal bytes.
pub fn persist_input(
    substrate: &str,
    activation: u64,
    network: &str,
    submission: u64,
    input_index: usize,
    txid: &str,
    vout: u32,
    value: u64,
    script_sig: &[u8],
    witness: &[Vec<u8>],
    sequence: u32,
) -> io::Result<()> {
    validate_substrate(substrate)?;
    validate_network(network)?;

    if submission == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "submission must be greater than zero",
        ));
    }

    if txid.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "previous output txid cannot be empty",
        ));
    }

    let input_dir = input_path(
        substrate,
        activation,
        network,
        submission,
        input_index,
    );

    let input_file = input_dir.join("input");

    let witness_entries = witness
        .iter()
        .enumerate()
        .map(|(index, item)| {
            format!(
                "witness.{}={}",
                index,
                hex::encode(item),
            )
        })
        .collect::<Vec<_>>();

    let mut contents = vec![
        format!("input_index={}", input_index),
        format!("previous_output.txid={}", txid),
        format!("value={}", value),
        format!("script_sig={}", hex::encode(script_sig)),
        format!("witness_count={}", witness.len()),
        format!("sequence={}", sequence),
    ];

    contents.extend(witness_entries);

    // Persist the input record.
    write_payload_file(
        &input_file,
        contents.join("\n").as_bytes(),
    )?;

    // Persist VOUT behind its input directory.
    let vout_path = input_vout_path(
        substrate,
        activation,
        network,
        submission,
        input_index,
        vout,
    );

    write_payload_file(
        &vout_path,
        vout.to_string().as_bytes(),
    )
}

/// Load all inputs for one WirePacket submission.
///
/// Reads:
///
/// inputs/<input_index>/input
/// inputs/<input_index>/vout/<vout>
///
/// Returns persisted inputs sorted by input_index.
pub fn load_input(
    substrate: &str,
    activation: u64,
    network: &str,
    submission: u64,
) -> io::Result<Vec<PersistedInput>> {
    validate_substrate(substrate)?;
    validate_network(network)?;

    if submission == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "submission must be greater than zero",
        ));
    }

    let inputs_dir = wirepackets_path(
        substrate,
        activation,
        network,
        submission,
    )
    .join("inputs");

    if !inputs_dir.exists() {
        return Ok(Vec::new());
    }

    let mut input_dirs = std::fs::read_dir(&inputs_dir)?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect::<Vec<_>>();

    input_dirs.sort_by_key(|path| {
        path.file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.parse::<usize>().ok())
            .unwrap_or(usize::MAX)
    });

    let mut inputs = Vec::with_capacity(input_dirs.len());

    for input_dir in input_dirs {
        let input_file = input_dir.join("input");

        if !input_file.is_file() {
            continue;
        }

        let contents = std::fs::read_to_string(&input_file)?;

        let mut input_index = None;
        let mut txid = None;
        let mut input_value = None;
        let mut script_sig = None;
        let mut witness_count = None;
        let mut witness_entries = Vec::<(usize, Vec<u8>)>::new();
        let mut sequence = None;

        for line in contents.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };

            match key {
                "input_index" => {
                    input_index = Some(value.parse::<usize>().map_err(|_| {
                        io::Error::new(
                            io::ErrorKind::InvalidData,
                            "invalid input_index",
                        )
                    })?);
                }

                "previous_output.txid" => {
                    txid = Some(value.to_string());
                }

                "value" => {
                    input_value = Some(value.parse::<u64>().map_err(|_| {
                        io::Error::new(
                            io::ErrorKind::InvalidData,
                            "invalid input value",
                        )
                    })?);
                }

                "script_sig" => {
                    script_sig = Some(hex::decode(value).map_err(|_| {
                        io::Error::new(
                            io::ErrorKind::InvalidData,
                            "invalid script_sig hex",
                        )
                    })?);
                }

                "witness_count" => {
                    witness_count = Some(value.parse::<usize>().map_err(|_| {
                        io::Error::new(
                            io::ErrorKind::InvalidData,
                            "invalid witness_count",
                        )
                    })?);
                }

                "sequence" => {
                    sequence = Some(value.parse::<u32>().map_err(|_| {
                        io::Error::new(
                            io::ErrorKind::InvalidData,
                            "invalid sequence",
                        )
                    })?);
                }

                _ if key.starts_with("witness.") => {
                    let index = key["witness.".len()..]
                        .parse::<usize>()
                        .map_err(|_| {
                            io::Error::new(
                                io::ErrorKind::InvalidData,
                                "invalid witness index",
                            )
                        })?;

                    let bytes = hex::decode(value).map_err(|_| {
                        io::Error::new(
                            io::ErrorKind::InvalidData,
                            "invalid witness hex",
                        )
                    })?;

                    witness_entries.push((index, bytes));
                }

                _ => {}
            }
        }

        witness_entries.sort_by_key(|(index, _)| *index);

        // Ensure witness indexes are contiguous and start at zero.
        for (expected, (actual, _)) in witness_entries.iter().enumerate() {
            if *actual != expected {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "witness indexes are not contiguous",
                ));
            }
        }

        let witness = witness_entries
            .into_iter()
            .map(|(_, bytes)| bytes)
            .collect::<Vec<_>>();

        let persisted_witness_count = witness_count.unwrap_or(witness.len());

        if witness.len() != persisted_witness_count {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "witness entry count does not match witness_count",
            ));
        }

        // Read VOUT from the input's nested VOUT directory.
        let vout_dir = input_dir.join("vout");

        if !vout_dir.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "missing persisted vout directory",
            ));
        }

        let mut vout_entries = std::fs::read_dir(&vout_dir)?
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.path().is_file())
            .collect::<Vec<_>>();

        vout_entries.sort_by_key(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .parse::<u32>()
                .unwrap_or(u32::MAX)
        });

        let vout_entry = vout_entries.first().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "missing persisted vout",
            )
        })?;

        let previous_output_vout = vout_entry
            .file_name()
            .to_string_lossy()
            .parse::<u32>()
            .map_err(|_| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "invalid persisted vout index",
                )
            })?;

        let persisted_vout = std::fs::read_to_string(vout_entry.path())?;

        if persisted_vout.trim() != previous_output_vout.to_string() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "persisted vout does not match its directory",
            ));
        }

        let input = PersistedInput {
            input_index: input_index.ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "missing input_index",
                )
            })?,
            previous_output_txid: txid.ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "missing previous_output.txid",
                )
            })?,
            previous_output_vout,
            value: input_value.ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "missing input value",
                )
            })?,
            script_sig: script_sig.ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "missing script_sig",
                )
            })?,
            witness,
            sequence: sequence.ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "missing sequence",
                )
            })?,
        };

        inputs.push(input);
    }

    inputs.sort_by_key(|input| input.input_index);

    Ok(inputs)
}


/// Serialized TX file for one WirePackets submission.
///
/// ~/.qp/substrates/<substrate>/activations/<activation>/network/<network>/wirepackets/<submission>/psbt
pub fn psbt_file_path(
    substrate: &str,
    activation: u64,
    network: &str,
    submission: u64,
) -> PathBuf {
    wirepackets_path(
        substrate,
        activation,
        network,
        submission,
    )
    .join("psbt")
}

/// Atomically persist the PSBT for one submission.
pub fn persist_psbt(
    substrate: &str,
    activation: u64,
    network: &str,
    submission: u64,
    psbt: &[u8],
) -> io::Result<()> {
    validate_substrate(substrate)?;
    validate_network(network)?;

    let directory = wirepackets_path(
        substrate,
        activation,
        network,
        submission,
    );

    fs::create_dir_all(&directory)?;

    let path = psbt_file_path(
        substrate,
        activation,
        network,
        submission,
    );

    write_payload_file(
        &path,
        psbt,
    )
}

/// Load the persisted PSBT belonging to one submission.
pub fn load_psbt(
    substrate: &str,
    activation: u64,
    network: &str,
    submission: u64,
) -> io::Result<Vec<u8>> {
    validate_substrate(substrate)?;
    validate_network(network)?;

    let path = psbt_file_path(
        substrate,
        activation,
        network,
        submission,
    );

    let metadata = fs::metadata(&path)?;

    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "PSBT submission is not a file: {}",
                path.display(),
            ),
        ));
    }

    fs::read(path)
}



/// Signed Bitcoin transaction file for one WirePackets submission.
///
/// ~/.qp/substrates/<substrate>/activations/<activation>/network/<network>/
/// wirepackets/<submission>/transaction
pub fn signed_bitcoin_transaction_path(
    substrate: &str,
    activation: u64,
    network: &str,
    submission: u64,
) -> PathBuf {
    wirepackets_path(
        substrate,
        activation,
        network,
        submission,
    )
    .join("transaction")
}

/// Atomically persist the serialized signed Bitcoin transaction.
///
/// `transaction` contains the raw Bitcoin consensus serialization,
/// including SegWit witness data when present.
pub fn persist_signed_bitcoin_transaction(
    substrate: &str,
    activation: u64,
    network: &str,
    submission: u64,
    transaction: &[u8],
) -> io::Result<()> {
    validate_substrate(substrate)?;
    validate_network(network)?;

    if transaction.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "signed Bitcoin transaction cannot be empty",
        ));
    }

    let path = signed_bitcoin_transaction_path(
        substrate,
        activation,
        network,
        submission,
    );

    write_payload_file(
        &path,
        transaction,
    )
}

/// Load the persisted signed Bitcoin transaction.
pub fn load_signed_bitcoin_transaction(
    substrate: &str,
    activation: u64,
    network: &str,
    submission: u64,
) -> io::Result<Vec<u8>> {
    validate_substrate(substrate)?;
    validate_network(network)?;

    let path = signed_bitcoin_transaction_path(
        substrate,
        activation,
        network,
        submission,
    );

    let metadata = fs::metadata(&path)?;

    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "signed Bitcoin transaction is not a file: {}",
                path.display(),
            ),
        ));
    }

    let transaction = fs::read(path)?;

    if transaction.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "persisted signed Bitcoin transaction is empty",
        ));
    }

    Ok(transaction)
}


/// Finalized settlement file for one WirePackets submission.
///
/// ~/.qp/substrates/<substrate>/activations/<activation>/network/<network>/
/// wirepackets/<submission>/finalized
pub fn finalized_file_path(
    substrate: &str,
    activation: u64,
    network: &str,
    submission: u64,
) -> PathBuf {
    wirepackets_path(
        substrate,
        activation,
        network,
        submission,
    )
    .join("finalized")
}

/// Atomically persist the serialized FinalizedSettlement.
///
/// Serialization is owned by bit-miner because FinalizedSettlement
/// is a bit-miner type and must not be imported into qp-hd.
pub fn persist_finalized(
    substrate: &str,
    activation: u64,
    network: &str,
    submission: u64,
    finalized: &[u8],
) -> io::Result<()> {
    validate_substrate(substrate)?;
    validate_network(network)?;

    if submission == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "submission must be greater than zero",
        ));
    }

    if finalized.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "finalized settlement cannot be empty",
        ));
    }

    let path = finalized_file_path(
        substrate,
        activation,
        network,
        submission,
    );

    write_payload_file(
        &path,
        finalized,
    )
}

/// Load the serialized FinalizedSettlement for one submission.
///
/// Returns the exact bytes written by persist_finalized().
/// The caller in bit-miner is responsible for deserialization.
pub fn load_finalized(
    substrate: &str,
    activation: u64,
    network: &str,
    submission: u64,
) -> io::Result<Vec<u8>> {
    validate_substrate(substrate)?;
    validate_network(network)?;

    if submission == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "submission must be greater than zero",
        ));
    }

    let path = finalized_file_path(
        substrate,
        activation,
        network,
        submission,
    );

    let metadata = fs::metadata(&path)?;

    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "finalized settlement is not a file: {}",
                path.display(),
            ),
        ));
    }

    let contents = fs::read(path)?;

    if contents.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "persisted finalized settlement is empty",
        ));
    }

    Ok(contents)
}


/// Signing record for one wire-packet commitment:
/// ~/.qp/substrates/<substrate>/activations/<activation>/network/<network>/wirepacket/<commitment>/signing
pub fn wirepacket_signing_path(
    substrate: &str,
    activation: u64,
    network: &str,
    commitment: &str,
) -> PathBuf {
    network_path(substrate, activation, network)
        .join("wirepacket")
        .join(commitment)
        .join("signing")
}

/// Atomically persist the signing record associated with a wire-packet commitment.
pub fn persist_wirepacket_signing(
    substrate: &str,
    activation: u64,
    network: &str,
    commitment: &str,
    signing: &[u8],
) -> io::Result<()> {
    validate_substrate(substrate)?;
    validate_network(network)?;
    validate_commitment(commitment)?;

    write_payload_file(
        &wirepacket_signing_path(
            substrate,
            activation,
            network,
            commitment,
        ),
        signing,
    )
}

/// Load the persisted signing record for one wire-packet commitment.
pub fn load_wirepacket_signing(
    substrate: &str,
    activation: u64,
    network: &str,
    commitment: &str,
) -> io::Result<Vec<u8>> {
    validate_substrate(substrate)?;
    validate_network(network)?;
    validate_commitment(commitment)?;

    fs::read(wirepacket_signing_path(
        substrate,
        activation,
        network,
        commitment,
    ))
}

fn validate_commitment(commitment: &str) -> io::Result<()> {
    let decoded = hex::decode(commitment).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid wire-packet commitment",
        )
    })?;

    if decoded.len() != 32 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "wire-packet commitment must be 32 bytes",
        ));
    }

    Ok(())
}



// ------------------------------------------------------------
// Bitcoin Output Persistence
// ------------------------------------------------------------


#[derive(Debug, Clone)]
pub struct PersistedOutput {
    pub output_index: usize,
    pub vout: u32,
    pub value: u64,
    pub script_pubkey: Vec<u8>,
}

/// Output directory belonging to one WirePacket submission:
///
/// ~/.qp/substrates/<substrate>/activations/<activation>/network/<network>/
/// wirepackets/<submission>/outputs
pub fn outputs_path(
    substrate: &str,
    activation: u64,
    network: &str,
    submission: u64,
) -> PathBuf {
    wirepackets_path(
        substrate,
        activation,
        network,
        submission,
    )
    .join("outputs")
}

/// Canonical output file:
///
/// wirepackets/<submission>/outputs/outputs
pub fn outputs_file_path(
    substrate: &str,
    activation: u64,
    network: &str,
    submission: u64,
) -> PathBuf {
    outputs_path(
        substrate,
        activation,
        network,
        submission,
    )
    .join("outputs")
}

/// Persist all BitcoinPayload outputs for one submission.
///
/// Submission zero is a valid persisted budget unit.
///
/// Each line contains:
///
/// output_index<TAB>vout<TAB>value_sat<TAB>script_pubkey_hex
///
/// The entire output collection is atomically persisted as one file.
pub fn persist_outputs(
    substrate: &str,
    activation: u64,
    network: &str,
    submission: u64,
    outputs: &[(u32, u64, Vec<u8>)],
) -> io::Result<()> {
    validate_substrate(substrate)?;
    validate_network(network)?;

    if outputs.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "cannot persist an empty Bitcoin output collection",
        ));
    }

    let mut entries = Vec::with_capacity(outputs.len());

    for (index, (vout, value, script_pubkey)) in
        outputs.iter().enumerate()
    {
        if *vout as usize != index {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "output VOUT does not match output index: index={} vout={}",
                    index,
                    vout,
                ),
            ));
        }

        entries.push(format!(
            "{}\t{}\t{}\t{}",
            index,
            vout,
            value,
            hex::encode(script_pubkey),
        ));
    }

    let path = outputs_file_path(
        substrate,
        activation,
        network,
        submission,
    );

    write_payload_file(
        &path,
        entries.join("\n").as_bytes(),
    )
}

/// Load every output belonging to one submission.
///
/// Accepts every inclusive budget unit, including submission zero.
///
/// Performs one file read and parses outputs in their
/// original transaction order.
///
/// No directory enumeration or per-output file reads.
pub fn load_outputs(
    substrate: &str,
    activation: u64,
    network: &str,
    submission: u64,
) -> io::Result<Vec<PersistedOutput>> {
    validate_substrate(substrate)?;
    validate_network(network)?;

    let path = outputs_file_path(
        substrate,
        activation,
        network,
        submission,
    );

    let metadata = fs::metadata(&path)?;

    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "Bitcoin outputs path is not a regular file: {}",
                path.display(),
            ),
        ));
    }

    // One disk read for the entire output collection.
    let contents = fs::read_to_string(&path)?;

    let mut outputs = Vec::new();

    for (expected_index, line) in contents.lines().enumerate() {
        let mut fields = line.split('\t');

        let output_index = fields
            .next()
            .and_then(|value| value.parse::<usize>().ok())
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "invalid output index",
                )
            })?;

        let vout = fields
            .next()
            .and_then(|value| value.parse::<u32>().ok())
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "invalid output VOUT",
                )
            })?;

        let value = fields
            .next()
            .and_then(|value| value.parse::<u64>().ok())
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "invalid output value",
                )
            })?;

        let script_pubkey = fields
            .next()
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "missing output scriptPubKey",
                )
            })
            .and_then(|value| {
                hex::decode(value).map_err(|_| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        "invalid output scriptPubKey hex",
                    )
                })
            })?;

        if fields.next().is_some() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "unexpected fields in persisted Bitcoin output",
            ));
        }

        if output_index != expected_index {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "output indexes are not contiguous: expected={} actual={}",
                    expected_index,
                    output_index,
                ),
            ));
        }

        if vout as usize != output_index {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "output VOUT mismatch: index={} vout={}",
                    output_index,
                    vout,
                ),
            ));
        }

        outputs.push(PersistedOutput {
            output_index,
            vout,
            value,
            script_pubkey,
        });
    }

    if outputs.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "persisted Bitcoin outputs are empty",
        ));
    }

    Ok(outputs)
}


/// Exile persists only its output environment.
pub fn persist_exile_payload(
    substrate: &str,
    activation: u64,
    dimension: u128,
    network: &str,
    output_depth: &Depth,
) -> std::io::Result<()> {
    persist_payload_depth(
        &exile_payload_path(
            substrate,
            activation,
            dimension,
            network,
        ),
        output_depth,
    )
}

/// Recover a persisted Depth from its canonical representation.
pub fn load_payload_depth(
    path: &Path,
) -> std::io::Result<Depth> {
    let stored_path = fs::read_to_string(
        path.join("depth.path"),
    )?;

    let contents = fs::read_to_string(
        path.join("depth.objects"),
    )?;

    let mut depth = Depth::new(
        stored_path.trim_end_matches('\n').to_string(),
    );

    for (line_number, line) in contents.lines().enumerate() {
        let fields = line.split('\t').collect::<Vec<_>>();

        if fields.len() != 4 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!(
                    "invalid depth.objects entry at line {}",
                    line_number + 1,
                ),
            ));
        }

        let position = fields[0]
            .parse::<usize>()
            .map_err(|_| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "invalid depth position",
                )
            })?;

        let identifier_bytes = hex::decode(fields[1])
            .map_err(|error| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("invalid depth identifier: {error}"),
                )
            })?;

        let identifier = String::from_utf8(identifier_bytes)
            .map_err(|error| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!(
                        "depth identifier is not UTF-8: {error}"
                    ),
                )
            })?;

        let mass = fields[2]
            .parse::<u128>()
            .map_err(|_| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "invalid retained mass",
                )
            })?;

        let from = fields[3]
            .parse::<u64>()
            .map_err(|_| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "invalid retained source dimension",
                )
            })?;

        depth.insert(
            identifier,
            position,
            Retain { mass, from },
        );
    }

    Ok(depth)
}

/// Load the input environment belonging to a transit event.
pub fn load_event_payload(
    substrate: &str,
    activation: u64,
    dimension: u128,
    network: &str,
) -> std::io::Result<Depth> {
    load_payload_depth(
        &event_payload_path(
            substrate,
            activation,
            dimension,
            network,
        ),
    )
}



/// Load the output environment belonging to an exile event.
pub fn load_exile_payload(
    substrate: &str,
    activation: u64,
    dimension: u128,
    network: &str,
) -> std::io::Result<Depth> {
    load_payload_depth(
        &exile_payload_path(
            substrate,
            activation,
            dimension,
            network,
        ),
    )
}


pub fn qtm_open(
    name: String,
) {

    // --------------------------------------------------
    // 🔹 Namespace Resolution
    // --------------------------------------------------

    let root =
        substrate_root();

    let path =
        root.join(&name);

    // --------------------------------------------------
    // 🔹 Existence Validation
    // --------------------------------------------------

    if !path.exists() {

        println!(
            "❌ substrate does not exist: {}",
            name
        );

        return;
    }

    // --------------------------------------------------
    // 🔹 Recover Surfaces
    // --------------------------------------------------

    let dimension =
        fs::read_to_string(
            path.join("perm.dimension")
        )
        .expect("failed to read dimension");

    let indices =
        fs::read_to_string(
            path.join("perm.indices")
        )
        .expect("failed to read indices");

    let entropy =
        fs::read_to_string(
            path.join("perm.entropy")
        )
        .expect("failed to read entropy");

    let commitment =
        fs::read_to_string(
            path.join("qtm.commitment")
        )
        .expect("failed to read commitment");

    let coordinate =
        fs::read_to_string(
            path.join("qtm.coordinate")
        )
        .expect("failed to read coordinate");

    let sigma =
        fs::read_to_string(
            path.join("qtm.sigma")
        )
        .expect("failed to read sigma");

    let network =
        fs::read_to_string(
            path.join("qtm.network")
        )
        .expect("failed to read network");

    // --------------------------------------------------
    // 🔹 Observer Surface
    // --------------------------------------------------

    println!();

    println!("🌌 substrate opened");
    println!();

    println!("🔹 namespace:");
    println!("{}", path.display());

    println!();

    println!("🔹 indices:");
    println!("{}", indices.trim());

    println!();

    println!("🔹 entropy:");
    println!("{}", entropy.trim());

    println!();

    println!("🔹 PERM dimension:");
    println!("{}", dimension.trim());

    println!();

    println!("🔹 commitment:");
    println!("qp{}", commitment.trim());

    println!();

    println!("🔹 coordinate:");
    println!("0x{}", coordinate.trim());

    println!();

    println!("🔹 sigma:");
    println!("{}", sigma.trim());

    println!();

    println!("🔹 network:");
    println!("{}", network.trim());

    println!();
}

pub fn qtm_open_manifold(substrate: &str) -> Heritage {
    qtm_open_manifold_until(
        substrate,
        load_activation(substrate),
    )
}




pub fn qtm_open_manifold_until(
    substrate: &str,
    stop_activation: u64,
) -> Heritage {

    let root =
        substrate_root()
            .join(substrate);

    //
    // Reconstruct canonical PERM.
    //
    let indices_raw =
        fs::read_to_string(
            root.join("perm.indices")
        )
        .expect("missing perm.indices");

    let entropy =
        fs::read(
            root.join("perm.entropy")
        )
        .expect("missing perm.entropy");



    let indices:
        [u16; Perm::NUM_INDICES] =
        indices_raw
            .trim()
            .split(',')
            .map(
                |v|
                    v.parse::<u16>()
                        .expect("invalid index")
            )
            .collect::<Vec<_>>()
            .try_into()
            .expect("invalid index count");



    let perm =
        Perm::genesis_construct(
            &indices,
            &entropy,
        )
        .expect(
            "failed to reconstruct PERM"
        );



    let mut manifold =
        QuantPerm::new(
            perm
        );

    manifold
        .set_initial_dimension_from_perm();



    let mut heritage =
        Heritage {

            state:
                manifold,

            transition:
                TransitionHeritage {

                    tau: 0,

                    delta: 0,

                    gross_work: 0,

                    net_work: 0,

                    mirror_bytes: [0u8; 32],
                },
        };



    //
    // Pure manifold replay.
    //
    // Activation drives the replay,
    // not the filesystem.
    //
    while
        heritage
            .state
            .activations()
            < stop_activation
    {

        let retained_mass =
            heritage
                .state
                .retained_mass();



        let event =
            QP44Object::from_quantperm(
                heritage.state,
                retained_mass,
            )
            .next_receive();



        heritage =
            event.heritage;
    }



    heritage
}


pub fn qtm_close_manifold_until(
    mut heritage: Heritage,
    stop_activation: u64,
) -> Heritage {

    while heritage.state.activations() > stop_activation {

        heritage =
            heritage
                .state
                .exile();
    }

    heritage
}

pub fn qtm_close_heritage_until(
    mut heritage: Heritage,
    stop_activation: u64,
) -> Heritage {

    while heritage.state.activations() > stop_activation {

        heritage =
            heritage
                .state
                .exile();
    }

    heritage
}




     pub fn qtm_transit(
        substrate: &str,
        payload: u128,
        amount: u64,
    ) -> QP44Event {

        let activation = amount;

        
        let heritage = qtm_open_manifold_until(substrate, activation);


        let manifold = heritage.state;
    
        
    
            let object =
            QP44Object::from_quantperm(
                manifold,
                payload,
            );
    
        let new_event =
            object.next_receive();
    
        let activation =
            new_event
                .heritage
                .state
                .activations();
    
        let dimension =
            new_event
                .heritage
                .state
                .dimension();
    
        let path =
            substrate_root()
                .join(substrate)
                .join("events")
                .join(
                    format!(
                        "event_{}_{}",
                        activation,
                        dimension,
                    )
                );
    
        persist_heritage(
            &path,
            &new_event,
        );
    
        new_event
    }


    pub fn qtm_exile(
    substrate: &str,
) -> PQ44Event {
    let heritage = qtm_open_manifold(substrate);
    let activation = heritage.state.activations();

    let transit_path = event_path_at_activation(
        substrate,
        activation,
    )
    .unwrap_or_else(|| {
        panic!(
            "no persisted transit event for activation {}",
            activation,
        )
    });

    let qtm = load_qtm(&transit_path);
    let depth = load_depth(&transit_path)
    .unwrap_or_else(|error| {
        panic!(
            "failed to load event depth at {}: {}",
            transit_path.display(),
            error,
        )
    });

    let event = PQ44Event::balance(
        heritage,
        &qtm,
        depth,
    );

    let resulting_activation = event.heritage.state.activations();
    let dimension = event.heritage.state.dimension();

    let exile_path = substrate_root()
        .join(substrate)
        .join("events")
        .join(format!(
            "exile_{}_{}",
            resulting_activation,
            dimension,
        ));

    persist_heritage(
        &exile_path,
        &event,
    );

    println!(
        "EXILING {}",
        transit_path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy(),
    );

    fs::remove_dir_all(&transit_path)
        .expect("failed to remove transit event");

    println!(
        "ACTIVATIONS AFTER EXILE = {}",
        qtm_open_manifold(substrate)
            .state
            .activations(),
    );

    event
}

    fn activation_from_name(
        name: &str,
    ) -> Option<u64> {
    
        let rest =
            name
                .strip_prefix("event_")
                .or_else(|| name.strip_prefix("exile_"))?;
    
        rest.split('_')
            .next()?
            .parse::<u64>()
            .ok()
    }
    pub fn event_path_at_activation(
        substrate: &str,
        activation: u64,
    ) -> Option<PathBuf> {
    
        let events_root =
            substrate_root()
                .join(substrate)
                .join("events");
    
        fs::read_dir(events_root)
            .ok()?
            .filter_map(Result::ok)
            .find_map(|entry| {
    
                let name =
                    entry
                        .file_name()
                        .to_string_lossy()
                        .to_string();
    
                if !name.starts_with("event_") {
                    return None;
                }
    
                match activation_from_name(&name) {
                    Some(a) if a == activation => {
                        Some(entry.path())
                    }
    
                    _ => None,
                }
            })
    }
    
    
    pub fn exile_path_at_activation(
    substrate: &str,
    activation: u64,
) -> Option<PathBuf> {
    let events_root = substrate_root()
        .join(substrate)
        .join("events");

    fs::read_dir(events_root)
        .ok()?
        .filter_map(Result::ok)
        .find_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();

            if !name.starts_with("exile_") {
                return None;
            }

            match activation_from_name(&name) {
                Some(a) if a == activation => Some(entry.path()),
                _ => None,
            }
        })
}

    pub enum PersistedEvent {
        Transit(QP44Event),
        Exile(PQ44Event),
    }
    
pub fn load_event_at_activation(
    substrate: &str,
    activation: u64,
) -> PersistedEvent {
    let path = event_path_at_activation(substrate, activation)
        .or_else(|| exile_path_at_activation(substrate, activation))
        .unwrap_or_else(|| {
            panic!("event not found at activation {}", activation)
        });

    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();

    let heritage = if name.starts_with("event_") {
        qtm_open_manifold_until(substrate, activation)
    } else if name.starts_with("exile_") {
        let source_activation = activation
            .checked_add(1)
            .unwrap_or_else(|| {
                panic!(
                    "exile source activation overflow at activation {}",
                    activation,
                )
            });

        let source_heritage =
            qtm_open_manifold_until(substrate, source_activation);

        qtm_close_manifold_until(
            source_heritage,
            activation,
        )
    } else {
        panic!(
            "unknown persisted event namespace: {}",
            name,
        );
    };

    let qtm = load_qtm(&path);

    let depth = load_depth(&path)
        .unwrap_or_else(|error| {
            panic!(
                "failed to load persisted event depth at {}: {}",
                path.display(),
                error,
            )
        });

    if name.starts_with("event_") {
        PersistedEvent::Transit(QP44Event {
            heritage,
            qtm,
            depth,
        })
    } else {
        PersistedEvent::Exile(PQ44Event {
            heritage,
            qtm,
            depth,
        })
    }
}

pub fn bit_log_path(
    substrate: &str,
    activation: u64,
    network: &str,
    flow: &Flow,
) -> io::Result<PathBuf> {
    let activation_path = event_path_at_activation(
        substrate,
        activation,
    )
    .unwrap_or_else(|| {
        substrate_root()
            .join(substrate)
            .join("event")
            .join(activation.to_string())
    });

    let flow_name = match flow {
        Flow::Receive => "receive".to_string(),
        Flow::Change(delta) => format!("change-{delta}"),
    };

    let path = activation_path
        .join(network)
        .join("logs")
        .join(format!("bit-miner-{flow_name}.log"));

    let log_directory = path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Bitcoin runtime log path has no parent directory",
        )
    })?;

    fs::create_dir_all(log_directory)?;

    // Create the log if absent; preserve existing log contents.
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)?;

    Ok(path)
}