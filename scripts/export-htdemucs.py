"""Writes src-tauri/models/htdemucs.onnx.gz: how HTDemucs computes, without what it learned.

    pip install torch demucs onnx
    python scripts/export-htdemucs.py 955717e8.safetensors

The network's code is Demucs' own (MIT, github.com/adefossez/demucs). Its weights stay with their author: Qistara fetches
955717e8.safetensors from huggingface.co/adefossez/HTDemucs (the address is in stems.rs) and writes its 16-bit numbers as
32-bit ones into htdemucs.data; the graph says where in there each tensor is.
"""
import gzip, io, json, struct, sys, warnings
from pathlib import Path

import numpy as np
import onnx
import torch
from demucs.pretrained import get_model
from onnx import TensorProto, helper, numpy_helper
from onnx.reference import ReferenceEvaluator

warnings.filterwarnings("ignore")
torch.backends.mha.set_fastpath_enabled(False)  # (one operation of PyTorch's own, which ONNX doesn't have)
LENGTH, FRAMES = 343980, 336  # 7.8 s at 44.1 kHz, as in stems.rs
OUT = Path(__file__).parent.parent / "src-tauri/models/htdemucs.onnx.gz"


class Core(torch.nn.Module):
    """HTDemucs.forward without its two Fourier transforms, which stems.rs does: the sound and its spectrum go in, and for
    each part a spectrum and a sound come out."""

    def __init__(self, model):
        super().__init__()
        self.m = model

    def forward(self, mix, mag):
        out = {}

        def ispec(z, length=None, scale=0):
            out["spec"] = z
            return torch.zeros(1, 4, 2, 1)

        self.m._spec, self.m._magnitude, self.m._mask, self.m._ispec = lambda x: mag, lambda z: z, lambda z, m: m, ispec
        wave = self.m(mix)
        return out["spec"], wave


def exported():
    core = Core(get_model("htdemucs").models[0].eval()).eval()
    inputs = torch.randn(1, 2, LENGTH), torch.randn(1, 4, 2048, FRAMES)
    f = io.BytesIO()
    with torch.no_grad():
        torch.onnx.export(core, inputs, f, opset_version=17, dynamo=False, do_constant_folding=False, input_names=["mix", "mag"], output_names=["spec", "wave"])
    return onnx.load_from_string(f.getvalue())


def point_at(g, weights):
    """Every tensor of the weights becomes a place in htdemucs.data: twice as far in as in the file of 16-bit numbers."""
    with open(weights, "rb") as f:
        head = json.loads(f.read(struct.unpack("<Q", f.read(8))[0]))
    for t in g.graph.initializer:
        at = head.get(t.name.removeprefix("m."))
        if at and list(t.dims) == at["shape"]:
            a, b = at["data_offsets"]
            t.ClearField("raw_data")
            t.ClearField("float_data")
            t.data_type, t.data_location = TensorProto.FLOAT, TensorProto.EXTERNAL
            for key, value in (("location", "htdemucs.data"), ("offset", a * 2), ("length", (b - a) * 2)):
                t.external_data.add(key=key, value=str(value))


def fold(g):
    """Every shape is fixed, so what only works out sizes is worked out here. What's left is the network itself."""
    known, before = {}, -1
    while len(g.graph.node) != before:
        before = len(g.graph.node)
        m = onnx.ModelProto()
        m.CopyFrom(g)
        del m.graph.node[:]
        m.graph.node.extend([helper.make_node("Constant", [], [k], value=numpy_helper.from_array(np.asarray(v))) for k, v in known.items() if v.size <= 4096] + list(g.graph.node))
        shapes = {v.name: [d.dim_value for d in v.type.tensor_type.shape.dim] for v in onnx.shape_inference.infer_shapes(m, data_prop=True).graph.value_info}
        shapes |= {t.name: list(t.dims) for t in g.graph.initializer} | {k: list(v.shape) for k, v in known.items()} | {"mix": [1, 2, LENGTH], "mag": [1, 4, 2048, FRAMES]}
        nodes = []
        for n in g.graph.node:
            if n.op_type == "Constant":
                known[n.output[0]] = numpy_helper.to_array(n.attribute[0].t)
                continue
            if n.op_type == "Shape" and all(shapes.get(n.input[0], [0])):
                known[n.output[0]] = np.array(shapes[n.input[0]], np.int64)
                continue
            if len(n.input) and all(i in known or not i for i in n.input):
                values = {i: known[i] for i in n.input if i}
                infos = [helper.make_tensor_value_info(i, helper.np_dtype_to_tensor_dtype(v.dtype), v.shape) for i, v in values.items()]
                alone = helper.make_model(helper.make_graph([n], "alone", infos, [helper.make_empty_tensor_value_info(o) for o in n.output]), opset_imports=g.opset_import)
                out = ReferenceEvaluator(alone).run(None, values)
                # (the position codes are 11 MB as numbers and a few lines as sums: those stay sums)
                if sum(o.size for o in out) <= 4096 or all(o.size and (o == o.flat[0]).all() for o in out):
                    known.update(zip(n.output, out))
                    continue
            nodes.append(n)
        nodes = [onnx.NodeProto.FromString(n.SerializeToString()) for n in nodes]
        del g.graph.node[:]
        g.graph.node.extend(nodes)
    used = {i for n in g.graph.node for i in n.input} | {o.name for o in g.graph.output}
    consts = []
    for k, v in known.items():
        if k not in used:
            continue
        if v.size > 64 and (v == v.flat[0]).all():
            consts.append(helper.make_node("Constant", [], [k + "_shape"], value=numpy_helper.from_array(np.array(v.shape, np.int64))))
            consts.append(helper.make_node("ConstantOfShape", [k + "_shape"], [k], value=numpy_helper.from_array(np.array([v.flat[0]], v.dtype))))
        else:
            consts.append(helper.make_node("Constant", [], [k], value=numpy_helper.from_array(np.asarray(v))))
    nodes = consts + list(g.graph.node)
    del g.graph.node[:]
    g.graph.node.extend(nodes)
    del g.graph.value_info[:]


def shorten(g):
    """Names as short as they can be: they're half of the file."""
    short = {}
    for n in g.graph.node:
        n.name = ""
        for names in (n.input, n.output):
            for i, x in enumerate(names):
                if x and x not in ("mix", "mag", "spec", "wave"):
                    names[i] = short.setdefault(x, format(len(short), "x"))
    for t in g.graph.initializer:
        t.name = short[t.name]


g = exported()
point_at(g, sys.argv[1])
fold(g)
shorten(g)
OUT.write_bytes(gzip.compress(g.SerializeToString(), 9, mtime=0))
print(OUT, OUT.stat().st_size // 1024, "KB")
