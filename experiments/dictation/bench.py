"""Slovak dictation trial: WER, CER, speed and memory of offline models on FLEURS sk_sk (CC BY 4.0).

bench.py ENGINE MODEL_DIR --fleurs DIR [--n 100] [--threads 4] [--noise DB] [--shard I/N] [--out FILE]
ENGINE: nemo (transducer), canary, whisper (CTranslate2 directory)
"""
import argparse, csv, glob, json, os, random, re, resource, time
import numpy as np, soundfile as sf

def norm(s):
    s = s.lower().replace("–", " ").replace("-", " ")
    return re.sub(r"[^\w\s]", "", s).split()

def dist(a, b):
    p = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        c = [i]
        for j, y in enumerate(b, 1):
            c.append(min(p[j] + 1, c[-1] + 1, p[j - 1] + (x != y)))
        p = c
    return p[-1]

def load(engine, d, threads):
    f = lambda pat: sorted(glob.glob(os.path.join(d, pat)))[0]
    if engine == "whisper":
        from faster_whisper import WhisperModel
        m = WhisperModel(d, device="cpu", compute_type="int8", cpu_threads=threads)
        return lambda x: "".join(s.text for s in m.transcribe(x, language="sk", beam_size=1, condition_on_previous_text=False)[0]).strip()
    import sherpa_onnx
    R = sherpa_onnx.OfflineRecognizer
    if engine == "nemo":
        r = R.from_transducer(f("encoder*.onnx"), f("decoder*.onnx"), f("joiner*.onnx"), f("tokens.txt"), num_threads=threads, model_type="nemo_transducer")
    else:
        r = R.from_nemo_canary(f("encoder*.onnx"), f("decoder*.onnx"), f("tokens.txt"), src_lang="sk", tgt_lang="sk", num_threads=threads)
    def run(x):
        s = r.create_stream(); s.accept_waveform(16000, x); r.decode_stream(s); return s.result.text.strip()
    return run

if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("engine"); p.add_argument("model"); p.add_argument("--fleurs", required=True)
    p.add_argument("--n", type=int, default=100); p.add_argument("--threads", type=int, default=4)
    p.add_argument("--noise", type=float); p.add_argument("--shard", default="0/1"); p.add_argument("--out")
    a = p.parse_args()
    rows = list(csv.reader(open(f"{a.fleurs}/test.tsv", encoding="utf8"), delimiter="\t", quoting=csv.QUOTE_NONE))
    random.Random(7).shuffle(rows)
    i, n = map(int, a.shard.split("/")); rows = rows[: a.n][i::n]
    t = time.perf_counter(); run = load(a.engine, a.model, a.threads); run(np.zeros(16000, np.float32)); t_load = time.perf_counter() - t
    rng = np.random.default_rng(7); out = []
    for r in rows:
        x, sr = sf.read(f"{a.fleurs}/audio/test/{r[1]}", dtype="float32"); assert sr == 16000
        if a.noise is not None:
            x = x + (rng.standard_normal(len(x)) * np.sqrt((x ** 2).mean() / 10 ** (a.noise / 10))).astype(np.float32)
        t = time.perf_counter(); hyp = run(x); dt = time.perf_counter() - t
        g, h = norm(r[2]), norm(hyp)
        out.append(dict(id=r[1], ref=r[2], hyp=hyp, sec=len(x) / sr, t=dt, werr=dist(g, h), words=len(g), cerr=dist(" ".join(g), " ".join(h)), chars=len(" ".join(g))))
    S = lambda k: sum(o[k] for o in out)
    print(json.dumps(dict(model=os.path.basename(a.model.rstrip("/")), n=len(out), wer=round(100 * S("werr") / S("words"), 2), cer=round(100 * S("cerr") / S("chars"), 2),
        rtf=round(S("t") / S("sec"), 3), load_s=round(t_load, 1), ram_mb=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss // 1024, threads=a.threads, noise=a.noise)))
    if a.out:
        json.dump(out, open(a.out, "w"), ensure_ascii=False, indent=1)
