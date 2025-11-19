#!/usr/bin/env fish
# Project Ricochet — Arch/Wayland 1080p60+ PipeWire Capture Pipeline
# Usage:
#   ./scripts/capture_showcase.fish director [--fade] [--no-hud] [--instant] [--fps 60|120] [--monitor NAME]
#   ./scripts/capture_showcase.fish live     [--fade] [--no-hud] [--instant] [--fps 60|120] [--monitor NAME]

set -l SCRIPT_DIR (dirname (status --current-filename))
set -l REPO_ROOT (realpath "$SCRIPT_DIR/..")
set -g BRP_URL "http://127.0.0.1:15702"
set -l SHOWCASE_RES "project_ricochet::showcase::ShowcaseState"

# ---------------------------------------------------------------------------
# 1. Argument Parsing
# ---------------------------------------------------------------------------
if test (count $argv) -lt 1
    echo "Usage: ./scripts/capture_showcase.fish <director|live> [--fade] [--no-hud] [--instant] [--fps 60|120] [--monitor NAME]"
    exit 1
end

set -l MODE $argv[1]
if test "$MODE" != "director" -a "$MODE" != "live"
    echo "[ERROR] First argument must be 'director' or 'live' (got '$MODE')."
    exit 1
end

set -l ENABLE_FADE 0
set -l NO_HUD 0
set -l INSTANT 0
set -l CAPTURE_FPS 60
set -l MONITOR_OVERRIDE ""

set -l idx 2
while test $idx -le (count $argv)
    switch $argv[$idx]
        case "--fade"
            set ENABLE_FADE 1
        case "--no-hud"
            set NO_HUD 1
        case "--instant"
            set INSTANT 1
        case "--fps"
            set idx (math $idx + 1)
            if test $idx -le (count $argv)
                set CAPTURE_FPS $argv[$idx]
            end
        case "--monitor"
            set idx (math $idx + 1)
            if test $idx -le (count $argv)
                set MONITOR_OVERRIDE $argv[$idx]
            end
        case "*"
            echo "[WARN] Unknown flag ignored: $argv[$idx]"
    end
    set idx (math $idx + 1)
end

# ---------------------------------------------------------------------------
# 2. Host Environment & Backend Audit
# ---------------------------------------------------------------------------
set -l COMPOSITOR "$XDG_CURRENT_DESKTOP"
test -z "$COMPOSITOR"; and set COMPOSITOR "unknown-wayland"
echo "[CAPTURE] Compositor: $COMPOSITOR | WAYLAND_DISPLAY=$WAYLAND_DISPLAY | Mode: $MODE | Capture FPS: $CAPTURE_FPS"

for bin in ffmpeg ffprobe curl jq
    if not command -q $bin
        echo "[ERROR] Missing required dependency: $bin"
        echo "Install on Arch Linux: sudo pacman -S --needed ffmpeg curl jq"
        exit 1
    end
end

if not command -q gpu-screen-recorder
    echo "[ERROR] Hardware-accelerated capture backend 'gpu-screen-recorder' is not installed."
    echo "Install on Arch Linux: paru -S --needed gpu-screen-recorder"
    exit 1
end

# Resolve capture target (focused monitor via hyprctl, or first hardware monitor, or portal)
set -l CAPTURE_TARGET "$MONITOR_OVERRIDE"
if test -z "$CAPTURE_TARGET"
    if command -q hyprctl
        set CAPTURE_TARGET (hyprctl monitors -j 2>/dev/null | jq -r '.[] | select(.focused == true) | .name' | head -n 1)
    end
end
if test -z "$CAPTURE_TARGET"
    set CAPTURE_TARGET (gpu-screen-recorder --list-capture-options 2>/dev/null | awk -F'|' '$1 != "region" && $1 != "portal" && $1 != "" {print $1; exit}')
end
if test -z "$CAPTURE_TARGET"
    set CAPTURE_TARGET "portal"
end
echo "[CAPTURE] Video backend: gpu-screen-recorder (VAAPI/NVENC hardware encode) -> target '$CAPTURE_TARGET' @ 1920x1080 $CAPTURE_FPS fps"

# ---------------------------------------------------------------------------
# 3. Helpers for BRP Polling & Process Cleanup
# ---------------------------------------------------------------------------
function brp_get_showcase
    curl -sS --max-time 0.5 -X POST "$BRP_URL" \
        -H "Content-Type: application/json" \
        -d '{"jsonrpc":"2.0","id":1,"method":"world.get_resources","params":{"resource":"project_ricochet::showcase::ShowcaseState"}}' 2>/dev/null
end

set -l GAME_PID ""
set -l REC_PID ""

function stop_recorder --no-scope-shadowing
    test -n "$REC_PID"; or return
    if kill -0 $REC_PID 2>/dev/null
        kill -INT $REC_PID 2>/dev/null
        for i in (seq 1 60)
            kill -0 $REC_PID 2>/dev/null; or break
            sleep 0.1
        end
        if kill -0 $REC_PID 2>/dev/null
            echo "[WARN] Recorder ignored SIGINT for 6s; sending SIGTERM (graceful)."
            kill -TERM $REC_PID 2>/dev/null
            for i in (seq 1 60)
                kill -0 $REC_PID 2>/dev/null; or break
                sleep 0.1
            end
        end
    end
    set REC_PID ""
end

function cleanup_procs --on-event fish_exit --on-signal INT --on-signal TERM --no-scope-shadowing
    if test -n "$REC_PID"
        if kill -0 $REC_PID 2>/dev/null
            echo "[CAPTURE] Flushing recorder muxer (SIGINT)..."
            kill -INT $REC_PID 2>/dev/null
            wait $REC_PID 2>/dev/null
        end
        set REC_PID ""
    end
    if test -n "$GAME_PID"
        if kill -0 $GAME_PID 2>/dev/null
            kill -TERM $GAME_PID 2>/dev/null
            sleep 0.4
            if kill -0 $GAME_PID 2>/dev/null
                kill -KILL $GAME_PID 2>/dev/null
            end
        end
        set GAME_PID ""
    end
end


# ---------------------------------------------------------------------------
# 4. Prepare Output Directory & Ensure Binary is Built
# ---------------------------------------------------------------------------
set -l STAMP (date +"%Y%m%d_%H%M%S")
set -l OUT_DIR "$REPO_ROOT/captures/$STAMP"_"$MODE"
mkdir -p "$OUT_DIR"

set -l GAME_BIN "$REPO_ROOT/target/debug/project-ricochet"
set -l SYSROOT (rustc --print sysroot)
set -gx BEVY_ASSET_ROOT "$REPO_ROOT"
set -gx LD_LIBRARY_PATH "$REPO_ROOT/target/debug:$REPO_ROOT/target/debug/deps:$SYSROOT/lib/rustlib/x86_64-unknown-linux-gnu/lib:$SYSROOT/lib" $LD_LIBRARY_PATH
if not test -x "$GAME_BIN"
    echo "[CAPTURE] Building project-ricochet..."
    cargo build --manifest-path "$REPO_ROOT/Cargo.toml"
    or exit 1
end

# ---------------------------------------------------------------------------
# 5. Launch Project Ricochet at exact 1920x1080
# ---------------------------------------------------------------------------
set -l GAME_ARGS --resolution 1920x1080 --fullscreen --showcase $MODE --clean-hud
if test $NO_HUD -eq 1
    set -a GAME_ARGS --no-hud
end
if test $INSTANT -eq 1
    set -a GAME_ARGS --instant
end
if test "$MODE" = "director"
    set -a GAME_ARGS --exit-on-complete
end

echo "[CAPTURE] Launching: $GAME_BIN $GAME_ARGS"
pushd "$REPO_ROOT" >/dev/null
"$GAME_BIN" $GAME_ARGS >"$OUT_DIR/game.log" 2>&1 &
set GAME_PID $last_pid
popd >/dev/null

# Wait for BRP readiness (up to 25s)
echo "[CAPTURE] Waiting for bevy_remote ($BRP_URL) readiness..."
set -l brp_ready 0
for i in (seq 1 125)
    if not kill -0 $GAME_PID 2>/dev/null
        echo "[ERROR] Game exited before BRP became ready. Check $OUT_DIR/game.log"
        exit 1
    end
    set -l resp (brp_get_showcase)
    if test -n "$resp"
        set -l active_val (echo "$resp" | jq -r '.result.value | if has("active") then (.active|tostring) else empty end' 2>/dev/null)
        if test -n "$active_val"
            set brp_ready 1
            break
        end
    end
    sleep 0.2
end

if test $brp_ready -ne 1
    echo "[ERROR] Timed out waiting for bevy_remote on $BRP_URL"
    exit 1
end
echo "[CAPTURE] BRP connected."

# Wait for ShowcaseState.recording_active == true
if test "$MODE" = "live"
    echo "[CAPTURE] Live Mode ready — waiting for F9 / ShowcaseState.recording_active == true..."
else
    echo "[CAPTURE] Waiting for Showcase scene stabilization (recording_active == true)..."
end

set -l wait_limit 300
if test "$MODE" = "live"
    set wait_limit 1800
end

set -l started 0
for i in (seq 1 $wait_limit)
    if not kill -0 $GAME_PID 2>/dev/null
        echo "[ERROR] Game exited before recording started."
        exit 1
    end
    set -l resp (brp_get_showcase)
    set -l rec_flag (echo "$resp" | jq -r '.result.value.recording_active // false' 2>/dev/null)
    if test "$rec_flag" = "true"
        set started 1
        break
    end
    sleep 0.1
end

if test $started -ne 1
    echo "[ERROR] Timed out waiting for ShowcaseState.recording_active == true"
    exit 1
end

# ---------------------------------------------------------------------------
# 6. Resolve Isolated Per-App PipeWire Audio Stream (with safe fallback)
# ---------------------------------------------------------------------------
set -l APP_AUDIO_MATCH (gpu-screen-recorder --list-application-audio 2>/dev/null | grep -iE 'project-ricochet|ricochet' | head -n 1)
set -l AUDIO_ARG ""
if test -n "$APP_AUDIO_MATCH"
    set AUDIO_ARG "app:$APP_AUDIO_MATCH"
    echo "[CAPTURE] Isolated PipeWire app audio stream found: '$AUDIO_ARG'"
else
    # Also check pw-dump / pactl sink-inputs for application.name
    set -l PW_APP (pactl list sink-inputs 2>/dev/null | awk -F'"' '/application.name =/ {print $2}' | grep -iE 'project-ricochet|ricochet|alsa' | head -n 1)
    if test -n "$PW_APP"
        set -l GSR_CHECK (gpu-screen-recorder --list-application-audio 2>/dev/null | grep -Fx "$PW_APP" | head -n 1)
        if test -n "$GSR_CHECK"
            set AUDIO_ARG "app:$GSR_CHECK"
            echo "[CAPTURE] Isolated PipeWire app audio stream resolved via pactl: '$AUDIO_ARG'"
        end
    end
end

if test -z "$AUDIO_ARG"
    set AUDIO_ARG "default_output"
    echo "[WARN] Per-app PipeWire stream for 'project-ricochet' not exposed in --list-application-audio; falling back to default PipeWire monitor sink ('default_output')."
end

# ---------------------------------------------------------------------------
# 7. Start Hardware-Accelerated 1080p60+ Capture
# ---------------------------------------------------------------------------
set -l RAW_FILE "$OUT_DIR/raw_capture.mkv"
echo "[CAPTURE] Recording active -> $RAW_FILE"

env --default-signal=INT gpu-screen-recorder \
    -w "$CAPTURE_TARGET" \
    -s 1920x1080 \
    -f "$CAPTURE_FPS" \
    -fm cfr \
    -k h264 \
    -bm qp \
    -q very_high \
    -cr limited \
    -pixfmt yuv420 \
    -ac aac \
    -ab 320 \
    -a "$AUDIO_ARG" \
    -cursor no \
    -c mkv \
    -o "$RAW_FILE" >"$OUT_DIR/recorder.log" 2>&1 &
set REC_PID $last_pid

# Poll BRP until recording_active flips false or 31.0s hard timeout
set -l start_ms (date +%s%3N)
while true
    set -l now_ms (date +%s%3N)
    set -l elapsed_ms (math "$now_ms - $start_ms")
    if test $elapsed_ms -ge 31000
        echo "[CAPTURE] Reached 31.0s hard timeout — stopping capture."
        break
    end
    if not kill -0 $REC_PID 2>/dev/null
        echo "[WARN] Recorder exited early. Check $OUT_DIR/recorder.log"
        break
    end
    if not kill -0 $GAME_PID 2>/dev/null
        echo "[CAPTURE] Game exited — stopping capture."
        break
    end
    set -l resp (brp_get_showcase)
    set -l rec_flag (echo "$resp" | jq -r '.result.value.recording_active // false' 2>/dev/null)
    if test "$rec_flag" = "false"
        echo "[CAPTURE] ShowcaseState.recording_active flipped to false at "(math -s 2 "$elapsed_ms / 1000")"s — stopping capture."
        break
    end
    sleep 0.15
end

# Graceful SIGINT flush (never SIGKILL)
stop_recorder

# Shut down game cleanly in director mode
if test "$MODE" = "director"
    sleep 0.6
    if test -n "$GAME_PID"; and kill -0 $GAME_PID 2>/dev/null
        kill -TERM $GAME_PID 2>/dev/null
        wait $GAME_PID 2>/dev/null
    end
    set GAME_PID ""
end

if not test -s "$RAW_FILE"
    echo "[ERROR] Raw capture file missing or empty: $RAW_FILE"
    cat "$OUT_DIR/recorder.log"
    exit 1
end

# ---------------------------------------------------------------------------
# 8. Automated ffmpeg Post-Processing (Master + Discord/Social Cuts)
# ---------------------------------------------------------------------------
set -l RAW_DUR (ffprobe -v error -show_entries format=duration -of default=noprint_wrappers=1:nokey=1 "$RAW_FILE" 2>/dev/null)
test -z "$RAW_DUR"; and set RAW_DUR "30.0"
echo "[ENCODE] Raw capture duration: $RAW_DUR s"

set -l VF_CHAIN "scale=1920:1080:flags=lanczos,fps=60,format=yuv420p"
set -l AF_CHAIN "loudnorm=I=-14:TP=-1.0:LRA=11"
if test $ENABLE_FADE -eq 1
    set -l FADE_OUT_START (math -s 3 "max(0, $RAW_DUR - 0.15)")
    set VF_CHAIN "$VF_CHAIN,fade=t=in:st=0:d=0.15,fade=t=out:st=$FADE_OUT_START:d=0.15"
    set AF_CHAIN "$AF_CHAIN,afade=t=in:st=0:d=0.15,afade=t=out:st=$FADE_OUT_START:d=0.15"
end

set -l MASTER_MP4 "$OUT_DIR/master_1080p60.mp4"
set -l DISCORD_MP4 "$OUT_DIR/discord_1080p60.mp4"

echo "[ENCODE] Rendering archival master -> $MASTER_MP4"
ffmpeg -y -hide_banner -loglevel warning \
    -i "$RAW_FILE" \
    -vf "$VF_CHAIN" \
    -c:v libx264 -profile:v high -preset medium -crf 16 \
    -pix_fmt yuv420p -color_range tv -colorspace bt709 -color_primaries bt709 -color_trc bt709 \
    -af "$AF_CHAIN" -ar 48000 -ac 2 -c:a aac -b:a 320k \
    -movflags +faststart \
    "$MASTER_MP4"
or exit 1

# Compute 2-pass target video bitrate for < 21.5 MB total (guaranteed < 22 MB / < 25 MB)
set -l TARGET_TOTAL_KB (math -s 0 "(21.0 * 8192) / max(1, $RAW_DUR)")
set -l TARGET_VID_KB (math -s 0 "max(1500, min(5600, $TARGET_TOTAL_KB - 192))")
set -l PASSLOG "$OUT_DIR/ffmpeg2pass"
set -l VID_K (math -s 0 "$TARGET_VID_KB")k
set -l MAX_K (math -s 0 "$TARGET_VID_KB + 1200")k
set -l BUF_K (math -s 0 "$TARGET_VID_KB * 2")k

echo "[ENCODE] Rendering Discord/Social 2-pass cut ($VID_K video, <22MB target) -> $DISCORD_MP4"
ffmpeg -y -hide_banner -loglevel warning \
    -i "$RAW_FILE" \
    -vf "$VF_CHAIN" \
    -c:v libx264 -profile:v high -preset medium -b:v $VID_K -maxrate $MAX_K -bufsize $BUF_K \
    -pix_fmt yuv420p -color_range tv -colorspace bt709 -color_primaries bt709 -color_trc bt709 \
    -pass 1 -passlogfile "$PASSLOG" -an -f null /dev/null
or exit 1

ffmpeg -y -hide_banner -loglevel warning \
    -i "$RAW_FILE" \
    -vf "$VF_CHAIN" \
    -c:v libx264 -profile:v high -preset medium -b:v $VID_K -maxrate $MAX_K -bufsize $BUF_K \
    -pix_fmt yuv420p -color_range tv -colorspace bt709 -color_primaries bt709 -color_trc bt709 \
    -pass 2 -passlogfile "$PASSLOG" \
    -af "$AF_CHAIN" -ar 48000 -ac 2 -c:a aac -b:a 192k \
    -movflags +faststart \
    "$DISCORD_MP4"
or exit 1

rm -f "$PASSLOG"* 2>/dev/null

# ---------------------------------------------------------------------------
# 9. Summary Report
# ---------------------------------------------------------------------------
echo ""
echo "============================================================"
echo "  PROJECT RICOCHET — SHOWCASE CAPTURE COMPLETE"
echo "============================================================"
set -l MSZ (du -h "$MASTER_MP4" | awk '{print $1}')
set -l DSZ (du -h "$DISCORD_MP4" | awk '{print $1}')
echo "  Output Dir : $OUT_DIR"
echo "  Master Cut : $MASTER_MP4 ($MSZ)"
echo "  Discord Cut: $DISCORD_MP4 ($DSZ)"
echo "============================================================"
