# Source me: sets loader path for the dynamically linked dev build.
R="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export LD_LIBRARY_PATH="$R/target/debug:$R/target/debug/deps:$(rustc --print sysroot)/lib/rustlib/x86_64-unknown-linux-gnu/lib:$(rustc --print sysroot)/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export BEVY_ASSET_ROOT="$R"
