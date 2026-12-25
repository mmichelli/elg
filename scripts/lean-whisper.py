#!/usr/bin/env python3
"""Say a Whisper's steps again without the copying, for the engine to carry (crates/engine/src/lean.rs).

    lean-whisper.py FOLDER NAME OUT

FOLDER holds NAME-encoder.int8.onnx and NAME-decoder.int8.onnx as sherpa-onnx's script exports them (the Norwegian model:
scripts/nb-whisper).  Into OUT go NAME-encoder.onnx and NAME-decoder.onnx, of 40 to 110 kB: they hold the steps, and say of
each large table where it stands in FOLDER's files, which people have downloaded already.  Then both are run beside the export,
to see that the same numbers come out.  Needs numpy, onnx, and onnxruntime.

The export is right, and wasteful.  For every piece of a word it copies all that each layer keeps, with room for 448 pieces
however few there are, and each layer cuts the whole of what was heard into heads again.  Here the decoder keeps what it needs
in the shape it is used in, and makes nothing twice; and the encoder hands over what was heard ready for use, and weighs moments
against each other a few heads at a time, which is what it needs the most memory for.

The numbers are the same to the last bit, so that every line of a meeting is too.  That is the difficult part.  The runtime
joins steps when it opens a model, and what it joins, it rounds otherwise.  So the steps here are the ones it makes of the
export, in the same order, and two places keep it from joining what it doesn't join there: `row_of_scales` and `last_shape`.
"""
import os, sys
import numpy as np, onnx
from onnx import helper, numpy_helper, TensorProto

HEAD = 64                              # numbers in one head, in every Whisper
SCALE = np.float32(HEAD ** -0.25)      # what the queries and the keys are made smaller by, each
FIRST = 8                              # most pieces the decoder is given at once (four: the start, the language, the task, the times)
MICROSOFT = "com.microsoft"            # where the runtime keeps the joined steps

# ---- What an export holds --------------------------------------------------------------------------------------------

def number(b, i):
    n = shift = 0
    while True:
        c = b[i]; i += 1; n |= (c & 127) << shift; shift += 7
        if c < 128: return n, i

def fields(b, i, end):
    """The fields of a message, each its number, and where it starts and how long it is."""
    while i < end:
        key, i = number(b, i)
        if key & 7 == 0: _, after = number(b, i); yield key >> 3, i, after - i; i = after
        else:
            if key & 7 == 2: length, i = number(b, i)
            else: length = 8 if key & 7 == 1 else 4
            yield key >> 3, i, length; i += length

def places(path):
    """Where in the file the numbers of each table are, and how many bytes."""
    b = open(path, "rb").read(); found = {}
    for model, graph, size in fields(b, 0, len(b)):
        if model != 7: continue
        for part, table, length in fields(b, graph, graph + size):
            if part != 5: continue
            its = {field: (at, n) for field, at, n in fields(b, table, table + length) if field in (8, 9)}
            if 9 in its: found[b[its[8][0]:sum(its[8])].decode()] = its[9]
    return found

class Export:
    def __init__(self, folder, name):
        self.file = f"{name}.int8.onnx"; path = os.path.join(folder, self.file)
        self.model = onnx.load(path); self.places = places(path); graph = self.model.graph
        self.tables = {t.name: t for t in graph.initializer}; self.readers = {}
        for step in graph.node:
            for x in step.input: self.readers.setdefault(x, []).append(step)
        self.products = [step for step in graph.node if step.op_type == "MatMulInteger"]

    def layers(self): return sum(t.endswith(".attn_ln.weight") and ".cross_" not in t for t in self.tables)

    def weights(self, part):
        """What the product whose step is called `part` ("/…/" may stand in its name) multiplies with: the table, its scale and zero, and what is added."""
        step = next(s for s in self.products if s.name == part or part.endswith("/") and part in s.name)
        table, x = step.input[1], step.output[0]
        for op in "Cast", "Mul": x = next(s for s in self.readers[x] if s.op_type == op).output[0]
        added = [i for s in self.readers.get(x, []) if s.op_type == "Add" for i in s.input if i in self.tables]
        name = table.removesuffix("_quantized"); return [table, name + "_scale", name + "_zero_point"] + added[:1]

    def table(self, name):
        """The table, as the place in the export where its numbers are, or as itself where they are few."""
        at, length = self.places.get(name, (0, 0)); whole = self.tables[name]
        if length <= 64: return whole
        table = TensorProto(name=whole.name, data_type=whole.data_type, dims=whole.dims, data_location=TensorProto.EXTERNAL)
        for key, value in dict(location=self.file, offset=at, length=length).items(): table.external_data.add(key=key, value=str(value))
        return table

# ---- What is written -------------------------------------------------------------------------------------------------

def info(name, size, kind=TensorProto.FLOAT): return helper.make_tensor_value_info(name, kind, size)

class Steps:
    """Steps, the tables they use, and the size of what each makes.

    Every size is written down, with a name where it is not known: the runtime uses a piece of memory again only for what it
    knows to be of the same size.  `outer` are the steps around these, which keep the constants for all."""
    def __init__(self, export, outer=None): self.export = export; self.outer = outer; self.nodes = []; self.tables = {}; self.sizes = []

    def step(self, op, takes, makes, size=None, **how):
        self.nodes.append(helper.make_node(op, takes, [makes], name=makes, **how))
        if size is not None: self.sizes.append(info(makes, size))
        return makes

    def table(self, name): self.tables.setdefault(name, self.export.table(name)); return name

    def constant(self, name, value): self.tables[name] = numpy_helper.from_array(np.array(value), name); return name

    def norm(self, x, name, makes, size):
        return self.step("LayerNormalization", [x, self.table(name + ".weight"), self.table(name + ".bias")], makes, size, axis=-1, epsilon=float(np.float32(1e-5)))

    def gelu(self, x, makes, size): return self.step("Gelu", [x], makes, size, domain=MICROSOFT)

    def times(self, x, part, makes, size):
        """`x` made into bytes and multiplied with the weights of `part`."""
        return self.step("DynamicQuantizeMatMul", [x, *map(self.table, self.export.weights(part))], makes, size, domain=MICROSOFT)

    def in_bytes(self, x, makes):
        self.nodes.append(helper.make_node("DynamicQuantizeLinear", [x], [makes, makes + "_scale", makes + "_zero"], name=makes)); return makes

    def bytes_times(self, x, part, makes, size):
        """The same for several products of one `x`, which is `in_bytes` already."""
        table, scale, zero, *added = map(self.table, self.export.weights(part))
        return self.step("MatMulIntegerToFloat", [x, table, x + "_scale", scale, x + "_zero", zero, *added], makes, size, domain=MICROSOFT)

    def graph(self, name, takes, gives): return helper.make_graph(self.nodes, name, takes, gives, list(self.tables.values()), value_info=self.sizes)

def later(k): return f"_{k}" if k else ""      # how an export tells apart the steps of one name

def decoder(export):
    """Pieces of words in, with what each layer kept of those before; how likely each piece comes next out."""
    d = Steps(export); layers = export.layers(); words = "textDecoder.token_embedding.weight"
    pieces, wide = export.tables[words].dims; heads = wide // HEAD; line = [1, "said", wide]; said = [1, heads, "said", HEAD]
    # What a layer keeps, as the products take it: keys (numbers, pieces) and values (pieces, numbers), for each head.
    kept_keys, kept_values = [heads, HEAD, "after"], [heads, "after", HEAD]

    zero, one, two = (d.constant(name, np.int64([n])) for name, n in (("zero", 0), ("one", 1), ("two", 2)))
    in_heads, joined = d.constant("in_heads", np.int64([0, 0, heads, HEAD])), d.constant("joined", np.int64([0, 0, wide]))
    as_keys, as_values = d.constant("as_keys", np.int64([heads, HEAD, -1])), d.constant("as_values", np.int64([heads, -1, HEAD]))
    each_said = d.constant("each_said", np.int64([-1, heads, HEAD])); scale = d.constant("scale", SCALE)
    # 64 times one number, not the number: the runtime would join that with the product after it.
    row_of_scales = d.constant("row_of_scales", np.full(HEAD, SCALE))

    d.step("Shape", ["tokens"], "tokens_shape"); d.step("Gather", ["tokens_shape", one], "count", axis=0); d.step("Add", ["offset", "count"], "until")
    d.step("Gather", [d.table(words), "tokens"], "words", line, axis=0)
    d.step("Slice", [d.table("textDecoder.positional_embedding"), "offset", "until", zero], "where", ["said", wide])
    d.step("Add", ["words", "where"], "x", line)
    # Of the pieces given at once, none looks at those after it.
    d.constant("none_ahead", np.triu(np.full((FIRST, FIRST), -np.inf, np.float32), 1))
    d.step("Concat", ["count", "count"], "square", axis=0)
    d.step("Slice", ["none_ahead", d.constant("zeros", np.int64([0, 0])), "square", d.constant("both", np.int64([0, 1]))], "ahead", ["said", "said"])

    def layer(g, i):
        """The steps of layer `i`, into `g`: of `line_in`, `keys_in` and `values_in` (all kept before), and `heard_keys` and `heard_values`."""
        name, block = f"l{i}_", f"textDecoder.blocks.{i}."
        def cut(x, makes): return g.step("Transpose", [g.step("Reshape", [x, in_heads], makes + "_cut", [1, "said", heads, HEAD])], makes, said, perm=[0, 2, 1, 3])
        def join(x, makes): return g.step("Reshape", [g.step("Transpose", [x], makes + "_back", [1, "said", heads, HEAD], perm=[0, 2, 1, 3]), joined], makes, line)
        # What was said before.
        x = g.in_bytes(g.norm("line_in", block + "attn_ln", name + "a", line), name + "a8")
        q = g.bytes_times(x, f"/query{later(2 * i)}/", name + "q", line)
        k = g.step("Mul", [g.bytes_times(x, f"/key{later(i)}/", name + "k", line), scale], name + "k_scaled", line)
        v = g.bytes_times(x, f"/value{later(i)}/", name + "v", line)
        k = g.step("Reshape", [g.step("Transpose", [k], name + "k_turned", [1, wide, "said"], perm=[0, 2, 1]), as_keys], name + "k_new", [heads, HEAD, "said"])
        v = g.step("Transpose", [g.step("Reshape", [v, each_said], name + "v_cut", ["said", heads, HEAD])], name + "v_new", [heads, "said", HEAD], perm=[1, 0, 2])
        old_k = g.step("Slice", [g.step("Reshape", ["keys_in", as_keys], name + "k_room", [heads, HEAD, "room"]), zero, "offset", two], name + "k_old", [heads, HEAD, "before"])
        old_v = g.step("Slice", [g.step("Reshape", ["values_in", as_values], name + "v_room", [heads, "room", HEAD]), zero, "offset", one], name + "v_old", [heads, "before", HEAD])
        k = g.step("Concat", [old_k, k], name + "k_all", kept_keys, axis=2); v = g.step("Concat", [old_v, v], name + "v_all", kept_values, axis=1)
        q = g.step("Mul", [cut(q, name + "q_heads"), row_of_scales], name + "q_scaled", said)
        near = g.step("Softmax", [g.step("Add", [g.step("MatMul", [q, k], name + "qk"), "ahead"], name + "qk_behind")], name + "near", axis=-1)
        o = join(g.step("MatMul", [near, v], name + "said", said), name + "said_line")
        x = g.step("Add", ["line_in", g.times(o, f"/out{later(2 * i)}/", name + "o", line)], name + "x1", line)
        # What was heard.
        q = g.times(g.norm(x, block + "cross_attn_ln", name + "c", line), f"/query{later(2 * i + 1)}/", name + "cq", line)
        q = g.step("Mul", [cut(q, name + "cq_heads"), row_of_scales], name + "cq_scaled", said); moments = [1, heads, "said", "heard"]
        near = g.step("Softmax", [g.step("MatMul", [q, "heard_keys"], name + "cqk", moments)], name + "c_near", moments, axis=-1)
        o = join(g.step("MatMul", [near, "heard_values"], name + "c_heard", said), name + "c_line")
        x = g.step("Add", [x, g.times(o, f"/out{later(2 * i + 1)}/", name + "co", line)], name + "x2", line)
        # And what it makes of both.
        wider = [1, "said", 4 * wide]
        y = g.gelu(g.times(g.norm(x, block + "mlp_ln", name + "m", line), f"/mlp/mlp.0{later(i)}/", name + "m1", wider), name + "m2", wider)
        return g.step("Add", [x, g.times(y, f"/mlp/mlp.2{later(i)}/", name + "m3", line)], name + "x3", line), k, v

    def any_of(g, first, end):
        """The layer from `first` to before `end` whose turn it is, into `g`.  Each has its weights in its own graph: only there does the runtime pack them for the product, which makes it more than twice as fast."""
        if end - first == 1: return layer(g, first)
        half = (first + end) // 2; name = f"to{first}_{end}_"; d.constant(f"half{half}", np.int64(half))
        def side(first, end, which):
            inner = Steps(export, d); x, k, v = any_of(inner, first, end)
            return inner.graph(name + which, [], [info(x, line), info(k, kept_keys), info(v, kept_values)])
        g.step("Less", ["turn", f"half{half}"], name + "first"); makes = [name + "x", name + "k", name + "v"]
        g.nodes.append(helper.make_node("If", [name + "first"], makes, name=name + "either", then_branch=side(first, half, "first"), else_branch=side(half, end, "second")))
        return makes

    # The layers are the turns of a Scan, which looks at a layer's part of what was heard and kept where it stands, and copies none of it.
    body = Steps(export, d); x, k, v = any_of(body, 0, layers); d.constant("next", np.int64(1)); body.step("Add", ["turn", "next"], "turn_out")
    turn = body.graph("layer", [info("turn", [], TensorProto.INT64), info("line_in", line), info("keys_in", ["a", "b", "c"]), info("values_in", ["d", "e", "f"]),
                                info("heard_keys", [1, heads, HEAD, "heard"]), info("heard_values", [1, heads, "heard", HEAD])],
                      [info("turn_out", [], TensorProto.INT64), info(x, line), info(k, kept_keys), info(v, kept_values)])
    d.nodes.append(helper.make_node("Scan", [d.constant("start", np.int64(0)), "x", "in_n_layer_self_k_cache", "in_n_layer_self_v_cache", "n_layer_cross_k", "n_layer_cross_v"],
                                    ["turns", "x_out", "out_n_layer_self_k_cache", "out_n_layer_self_v_cache"], name="layers", num_scan_inputs=4, body=turn))
    d.norm("x_out", "textDecoder.ln", "last", line)
    d.step("MatMul", [words, d.step("Transpose", ["last"], "last_turned", [1, wide, "said"], perm=[0, 2, 1])], "likely", [1, pieces, "said"])
    d.step("Transpose", ["likely"], "logits", perm=[0, 2, 1])
    # The library's first call hands in empty rooms, in the export's shape: whatever the shape, it holds nothing yet.
    return d.graph("decoder", [info("tokens", [1, "said"], TensorProto.INT64), info("in_n_layer_self_k_cache", [layers, "a", "b", "c"]), info("in_n_layer_self_v_cache", [layers, "d", "e", "f"]),
                               info("n_layer_cross_k", [layers, 1, heads, HEAD, "heard"]), info("n_layer_cross_v", [layers, 1, heads, "heard", HEAD]), info("offset", [1], TensorProto.INT64)],
                   [info("logits", [1, "said", pieces]), info("out_n_layer_self_k_cache", [layers, *kept_keys]), info("out_n_layer_self_v_cache", [layers, *kept_values])])

def encoder(export):
    """Sound in, and out what each of the decoder's layers looks up in it."""
    e = Steps(export); wide = export.tables["audioEncoder.ln_post.weight"].dims[0]; heads = wide // HEAD; line = ["n", "heard", wide]
    zero, joined = e.constant("zero", np.int64([0])), e.constant("joined", np.int64([0, 0, wide]))
    in_heads, scale, row_of_scales = e.constant("in_heads", np.int64([0, 0, heads, HEAD])), e.constant("scale", SCALE), e.constant("row_of_scales", np.full(HEAD, SCALE))
    few = heads // 3; thirds = e.constant("thirds", np.int64([few] * 3))
    as_queries, as_keys = ["n", heads, "heard", HEAD], ["n", heads, HEAD, "heard"]
    def cut(x, makes, size=as_queries, perm=(0, 2, 1, 3)): return e.step("Transpose", [e.step("Reshape", [x, in_heads], makes + "_cut", ["n", "heard", heads, HEAD])], makes, size, perm=perm)
    def cut_keys(x, makes): return cut(x, makes, as_keys, (0, 2, 3, 1))
    def in_thirds(x, size):
        parts = [f"{x}_{j}" for j in range(3)]; e.nodes.append(helper.make_node("Split", [x, thirds], parts, name=x + "_thirds", axis=1))
        e.sizes += [info(part, ["n", few, *size]) for part in parts]; return parts

    x = "mel"
    for i, conv in enumerate(s for s in export.model.graph.node if s.op_type == "Conv"):
        how = {a.name: helper.get_attribute_value(a) for a in conv.attribute}; size = ["n", wide, "heard" if i else "T"]
        x = e.step("Conv", [x, *map(e.table, conv.input[1:])], f"conv{i}", size, **{key: how[key] for key in ("kernel_shape", "pads", "strides")})
        x = e.gelu(x, f"conv{i}_gelu", size)
    e.step("Shape", [x], "moments", start=2, end=3)
    e.step("Slice", [e.table("audioEncoder.positional_embedding"), zero, "moments", zero], "where", ["heard", wide])
    x = e.step("Add", [e.step("Transpose", [x], "turned", line, perm=[0, 2, 1]), "where"], "x", line)
    for i in range(export.layers()):
        name, block, at = f"l{i}_", f"audioEncoder.blocks.{i}.", f"/blocks.{i}/"
        y = e.in_bytes(e.norm(x, block + "attn_ln", name + "a", line), name + "a8")
        q = e.step("Mul", [cut(e.bytes_times(y, at + "attn/query/", name + "q", line), name + "q_heads"), row_of_scales], name + "q_scaled", as_queries)
        k = cut_keys(e.step("Mul", [e.bytes_times(y, at + "attn/key/", name + "k", line), scale], name + "k_scaled", line), name + "k_heads")
        v = cut(e.bytes_times(y, at + "attn/value/", name + "v", line), name + "v_heads")
        # Every moment weighed against every other is the largest thing there is.  Each third of the heads takes the room of the one before.
        did, moments = [], ["n", few, "heard", "heard"]
        for j, (q3, k3, v3) in enumerate(zip(in_thirds(q, ["heard", HEAD]), in_thirds(k, [HEAD, "heard"]), in_thirds(v, ["heard", HEAD]))):
            near = e.step("Softmax", [e.step("MatMul", [q3, k3], f"{name}qk_{j}", moments)], f"{name}near_{j}", moments, axis=-1)
            did.append(e.step("MatMul", [near, v3], f"{name}heard_{j}", ["n", few, "heard", HEAD]))
        o = e.step("Transpose", [e.step("Concat", did, name + "heard", as_queries, axis=1)], name + "heard_back", ["n", "heard", heads, HEAD], perm=[0, 2, 1, 3])
        o = e.step("Reshape", [o, joined], name + "heard_line", line)
        x = e.step("Add", [x, e.times(o, at + "attn/out/", name + "o", line)], name + "x1", line); wider = ["n", "heard", 4 * wide]
        y = e.gelu(e.times(e.norm(x, block + "mlp_ln", name + "m", line), at + "mlp/mlp.0/", name + "m1", wider), name + "m2", wider)
        x = e.step("Add", [x, e.times(y, at + "mlp/mlp.2/", name + "m3", line)], name + "x2", line)
    # The last sum is asked for its shape too: used once only, the runtime would join it with the norm after it.
    e.step("Shape", [x], "length", start=0, end=2); last_shape = e.step("Concat", ["length", e.constant("heads", np.int64([heads, HEAD]))], "last_shape", axis=0)
    y = e.in_bytes(e.norm(x, "audioEncoder.ln_post", "post", line), "post8"); keys, values = [], []; in_heads = last_shape
    of_decoder = [s.name for s in export.products if "/blocks." not in s.name]
    for i, (key, value) in enumerate(zip([s for s in of_decoder if "key" in s], [s for s in of_decoder if "value" in s], strict=True)):
        k = cut_keys(e.step("Mul", [e.bytes_times(y, key, f"key{i}", line), scale], f"key{i}_scaled", line), f"key{i}_heads")
        v = cut(e.bytes_times(y, value, f"value{i}", line), f"value{i}_heads")
        keys.append(e.step("Unsqueeze", [k, zero], f"key{i}_of", [1, *as_keys])); values.append(e.step("Unsqueeze", [v, zero], f"value{i}_of", [1, *as_queries]))
    e.step("Concat", keys, "n_layer_cross_k", axis=0); e.step("Concat", values, "n_layer_cross_v", axis=0)
    mels = export.model.graph.input[0].type.tensor_type.shape.dim[1].dim_value
    return e.graph("encoder", [info("mel", ["n", mels, "T"])], [info("n_layer_cross_k", [len(keys), *as_keys]), info("n_layer_cross_v", [len(values), *as_queries])])

# ---- Is it the same? -------------------------------------------------------------------------------------------------

def compare(folder, name, out):
    """Run both on made-up sound of a few lengths, and count the numbers that differ."""
    import onnxruntime
    def session(file):
        options = onnxruntime.SessionOptions(); options.intra_op_num_threads = 2
        options.add_session_config_entry("session.model_external_initializers_file_folder_path", folder)
        return onnxruntime.InferenceSession(open(file, "rb").read(), options, providers=["CPUExecutionProvider"])
    whole = [session(os.path.join(folder, f"{name}-{part}.int8.onnx")) for part in ("encoder", "decoder")]
    lean = [session(os.path.join(out, f"{name}-{part}.onnx")) for part in ("encoder", "decoder")]
    about = whole[0].get_modelmeta().custom_metadata_map; assert about == lean[0].get_modelmeta().custom_metadata_map
    empty = np.zeros([int(about[size]) for size in ("n_text_layer", "n_text_ctx", "n_text_state")], np.float32)[:, None]
    random = np.random.default_rng(1); apart = tried = 0
    for frames in 150, 1200, 3000:
        mel = random.normal(0, .5, (1, 80, frames)).astype(np.float32); runs = []
        for encode, decode in whole, lean:
            heard = encode.run(None, {"mel": mel}); kept, before, pieces, made = [empty, empty], 0, [50258, 50259, 50359, 50363], []
            for _ in range(12):
                likely, *kept = decode.run(None, {"tokens": np.int64([pieces]), "in_n_layer_self_k_cache": kept[0], "in_n_layer_self_v_cache": kept[1],
                                                  "n_layer_cross_k": heard[0], "n_layer_cross_v": heard[1], "offset": np.int64([before])})
                made.append(likely[0]); before += len(pieces); pieces = [int(likely[0, -1].argmax())]
            runs.append(np.concatenate(made))
        apart += int((runs[0] != runs[1]).sum()); tried += runs[0].size
    print(f"{name}: {apart} of {tried:,} numbers differ"); return apart == 0

def mark(path):
    """What the engine knows an export by, beside its length: see `mark` in crates/engine/src/lean.rs."""
    length = os.path.getsize(path); n = 0xcbf29ce484222325
    with open(path, "rb") as file:
        for i in range(64):
            file.seek(length // 64 * i)
            for byte in file.read(1024): n = (n ^ byte) * 0x100000001b3 % 2 ** 64
    return length, n

def main(folder, name, out):
    for part, steps in ("encoder", encoder), ("decoder", decoder):
        export = Export(folder, f"{name}-{part}")
        model = helper.make_model(steps(export), opset_imports=[helper.make_opsetid("", 17), helper.make_opsetid(MICROSOFT, 1)], ir_version=8, producer_name="elg")
        model.metadata_props.extend(export.model.metadata_props)      # the library reads the encoder's
        onnx.save(model, os.path.join(out, f"{name}-{part}.onnx")); length, known = mark(os.path.join(folder, export.file))
        print(f'Export {{ name: "{name}-{part}", length: {length:_}, mark: {known:#018x}, steps: include_bytes!("../lean/{name}-{part}.onnx") }},')
    return 0 if compare(folder, name, out) else 1

if __name__ == "__main__":
    if len(sys.argv) != 4: sys.exit(__doc__)
    sys.exit(main(*sys.argv[1:]))
