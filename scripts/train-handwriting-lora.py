#!/usr/bin/env python3
"""
Fine-tune microsoft/trocr-base-handwritten on a Grafium graph's personal
handwriting dataset using LoRA, then merge the adapter back into a standard
F16 model.safetensors folder inside <graph>/knowledge/handwriting/model/.

Because <graph>/knowledge/handwriting/ is synced by Grafium's USB and WebDAV
sync, the resulting personal model automatically syncs back to your tablet on
the next sync and is picked up automatically by Grafium's pure-Rust TrOCR engine.

Usage:
  python3 scripts/train-handwriting-lora.py --graph /path/to/your/graph

Requirements (one-time install in a venv on Desktop):
  pip install torch transformers peft safetensors pillow
"""

import argparse
import hashlib
import json
import shutil
import sys
from pathlib import Path


def parse_args():
    p = argparse.ArgumentParser(description="Fine-tune personal TrOCR handwriting model with LoRA")
    p.add_argument("--graph", required=True, help="Path to the Grafium graph root folder")
    p.add_argument(
        "--base-model",
        default="microsoft/trocr-base-handwritten",
        help="Base TrOCR Hugging Face model ID or local folder",
    )
    p.add_argument("--epochs", type=int, default=8, help="Training epochs (default: 8)")
    p.add_argument("--batch-size", type=int, default=4, help="Batch size (default: 4)")
    p.add_argument("--lr", type=float, default=1e-4, help="Learning rate (default: 1e-4)")
    p.add_argument("--rank", type=int, default=8, help="LoRA rank r (default: 8)")
    p.add_argument(
        "--output",
        default=None,
        help="Output model folder (default: <graph>/knowledge/handwriting/model)",
    )
    return p.parse_args()


def load_samples(dataset_dir: Path):
    jsonl = dataset_dir / "samples.jsonl"
    if not jsonl.is_file():
        sys.exit(f"No samples found at {jsonl}. Collect samples in Grafium first.")
    samples = []
    for line in jsonl.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line:
            continue
        rec = json.loads(line)
        img_path = dataset_dir / rec["image"]
        text = rec.get("text", "").strip()
        if img_path.is_file() and text:
            samples.append((img_path, text))
    if len(samples) < 5:
        sys.exit(f"Found only {len(samples)} valid samples; collect at least 5 (50+ recommended).")
    return samples


def main():
    args = parse_args()
    try:
        import torch
        from PIL import Image
        from peft import LoraConfig, get_peft_model
        from safetensors.torch import save_file
        from torch.utils.data import DataLoader, Dataset
        from transformers import TrOCRProcessor, VisionEncoderDecoderModel
    except ImportError as e:
        sys.exit(
            f"Missing dependency ({e}). Install with:\n"
            "  pip install torch transformers peft safetensors pillow"
        )

    graph = Path(args.graph).expanduser().resolve()
    dataset_dir = graph / "knowledge" / "handwriting"
    out_dir = Path(args.output).expanduser().resolve() if args.output else dataset_dir / "model"

    samples = load_samples(dataset_dir)
    print(f"Loaded {len(samples)} handwriting samples from {dataset_dir}")

    device = "cuda" if torch.cuda.is_available() else "cpu"
    print(f"Training on {device} from base model {args.base_model}")

    processor = TrOCRProcessor.from_pretrained(args.base_model)
    model = VisionEncoderDecoderModel.from_pretrained(args.base_model)
    model.config.decoder_start_token_id = processor.tokenizer.cls_token_id
    model.config.pad_token_id = processor.tokenizer.pad_token_id
    model.config.vocab_size = model.config.decoder.vocab_size

    lora_cfg = LoraConfig(
        r=args.rank,
        lora_alpha=args.rank * 2,
        lora_dropout=0.05,
        target_modules=["q_proj", "v_proj", "k_proj", "out_proj", "query", "value"],
    )
    model = get_peft_model(model, lora_cfg)
    model.print_trainable_parameters()
    model.to(device)

    class InkDataset(Dataset):
        def __len__(self):
            return len(samples)

        def __getitem__(self, idx):
            img_path, text = samples[idx]
            img = Image.open(img_path).convert("RGB")
            pixel_values = processor(img, return_tensors="pt").pixel_values.squeeze(0)
            labels = processor.tokenizer(
                text, padding="max_length", max_length=64, truncation=True
            ).input_ids
            labels = [t if t != processor.tokenizer.pad_token_id else -100 for t in labels]
            return {"pixel_values": pixel_values, "labels": torch.tensor(labels, dtype=torch.long)}

    loader = DataLoader(InkDataset(), batch_size=args.batch_size, shuffle=True)
    optimizer = torch.optim.AdamW(model.parameters(), lr=args.lr, weight_decay=0.01)

    model.train()
    for epoch in range(1, args.epochs + 1):
        total_loss = 0.0
        for batch in loader:
            optimizer.zero_grad()
            out = model(
                pixel_values=batch["pixel_values"].to(device),
                labels=batch["labels"].to(device),
            )
            out.loss.backward()
            torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
            optimizer.step()
            total_loss += out.loss.item()
        print(f"Epoch {epoch}/{args.epochs} — loss: {total_loss / len(loader):.4f}")

    print("Merging LoRA weights into base model and exporting F16 safetensors…")
    merged = model.merge_and_unload().to("cpu")
    out_dir.mkdir(parents=True, exist_ok=True)

    state = {k: v.detach().to(torch.float16).contiguous() for k, v in merged.state_dict().items()}
    save_file(state, str(out_dir / "model.safetensors"))
    merged.config.save_pretrained(str(out_dir))
    processor.tokenizer.save_pretrained(str(out_dir))

    # Must match crates/handwriting/src/manifest.rs, or the app rejects the model.
    manifest = {
        "id": "trocr-base-personal",
        "license": "MIT",
        "name": f"TrOCR base (personal, {len(samples)} samples)",
        "engine": "trocr-candle-v1",
        "files": {
            name: hashlib.sha256((out_dir / name).read_bytes()).hexdigest()
            for name in ("model.safetensors", "config.json", "vocab.json", "merges.txt")
            if (out_dir / name).is_file()
        },
    }
    (out_dir / "model.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")

    # Remove extra tokenizer files not needed by trocr-candle-v1 to keep USB sync lean.
    for extra in ("tokenizer.json", "tokenizer_config.json", "special_tokens_map.json"):
        p = out_dir / extra
        if p.exists():
            p.unlink()

    print(f"\nDone! Personal model written to:\n  {out_dir}")
    print("Run your normal USB sync in Grafium to transfer it to your tablet automatically.")


if __name__ == "__main__":
    main()
