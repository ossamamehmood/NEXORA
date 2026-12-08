#!/usr/bin/env bash
# Builds the NEXORA launch film from source: score, narration, frames, mix, encodes.
# Usage: ./build.sh /path/to/kokoro-v1.0.onnx /path/to/voices-v1.0.bin
set -euo pipefail
cd "$(dirname "$0")"
MODEL=${1:?kokoro-v1.0.onnx path}; VOICES=${2:?voices-v1.0.bin path}
mkdir -p out && cd out
python3 ../music.py                       # out/music.wav
python3 ../voiceover.py "$MODEL" "$VOICES" # out/voice.wav
ffmpeg -loglevel error -y -i music.wav -i voice.wav -filter_complex \
  "[1:a]aformat=sample_rates=48000:channel_layouts=stereo,highpass=f=80,acompressor=threshold=-20dB:ratio=3:attack=5:release=80,equalizer=f=3500:t=q:w=1:g=2,asplit=2[vo][sc];[0:a]volume=0.85[mu];[mu][sc]sidechaincompress=threshold=0.03:ratio=6:attack=20:release=400[duck];[duck][vo]amix=inputs=2:normalize=0:weights=1 1.15,loudnorm=I=-16:TP=-1.5:LRA=11" \
  -ar 48000 final.wav
cd ..
node render.mjs full out/video.mp4      # silent 1920x1080 30 fps master
W=../../website/media
ffmpeg -loglevel error -y -i out/video.mp4 -i out/final.wav -map 0:v -map 1:a -vf scale=1600:900:flags=lanczos \
  -c:v libx264 -preset slow -crf 24 -pix_fmt yuv420p -movflags +faststart -c:a aac -b:a 192k -shortest $W/nexora-promo.mp4
ffmpeg -loglevel error -y -i out/video.mp4 -i out/final.wav -map 0:v -map 1:a -vf scale=1600:900:flags=lanczos \
  -c:v libvpx-vp9 -b:v 0 -crf 40 -row-mt 1 -c:a libopus -b:a 128k -shortest $W/nexora-promo.webm
ffmpeg -loglevel error -y -ss 59 -i out/video.mp4 -frames:v 1 -vf scale=1600:900 -q:v 4 $W/nexora-promo-poster.jpg
echo "Done: website/media/nexora-promo.{mp4,webm} and poster"
