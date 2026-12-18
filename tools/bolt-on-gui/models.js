/* Make a part model smaller without changing how it draws.
 *
 *   const models = require("./models.js");
 *   models.compact(glbBytes);   // a smaller .glb
 *
 * Three things are taken out of the file the viewer gets, and none of them
 * reaches the screen:
 *
 *   1. `TEXCOORD_0` and every other attribute the viewer never reads. Each part
 *      carries what a texture would need, but no part has a texture: the
 *      materials are flat colours. Dropping the coordinates takes 201 KB off
 *      the 70 part models.
 *   2. Float32 positions. A position is 12 bytes; the same point as a signed
 *      16-bit number is 6 bytes, and one scale and one offset for the whole
 *      part put them back where they were. The error is under a tenth of a
 *      millimetre on a part that is at most half a metre long, so the shape on
 *      screen is the same. The scale and the offset ride on the node, which is
 *      what `KHR_mesh_quantization` expects, so the viewer needs no change: it
 *      already applies a node's scale and translation.
 *   3. Spare views and padding. The binary chunk is rewritten with one packed
 *      view for each accessor that is still used.
 *
 * The .glb files in `assets/models` stay as they are; this runs at build time,
 * on the copy that goes into the page. `test-models.js` checks that the small
 * file draws the same triangles in the same place as the original.
 */

"use strict";

const MAGIC = 0x46546c67;
const CHUNK_JSON = 0x4e4f534a;
const CHUNK_BIN = 0x004e4942;

const SIZE = { 5120: 1, 5121: 1, 5122: 2, 5123: 2, 5125: 4, 5126: 4 };
const COUNT = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4, MAT4: 16 };

/// Split a .glb into its JSON and its binary chunk.
function read(glb) {
  if (glb.readUInt32LE(0) !== MAGIC) {
    throw new Error("models: not a .glb");
  }
  let offset = 12;
  let json = null;
  let bin = null;
  while (offset + 8 <= glb.length) {
    const length = glb.readUInt32LE(offset);
    const type = glb.readUInt32LE(offset + 4);
    const body = glb.subarray(offset + 8, offset + 8 + length);
    if (type === CHUNK_JSON) {
      json = JSON.parse(body.toString("utf8"));
    } else if (type === CHUNK_BIN) {
      bin = body;
    }
    offset += 8 + length + ((4 - (length % 4)) % 4);
  }
  if (!json || !bin) {
    throw new Error("models: the .glb has no JSON or no binary chunk");
  }
  return { json, bin };
}

/// Put a JSON chunk and a binary chunk back into one .glb.
function write(json, bin) {
  const text = Buffer.from(JSON.stringify(json), "utf8");
  const jsonChunk = Buffer.concat([text, Buffer.alloc((4 - (text.length % 4)) % 4, 0x20)]);
  const binChunk = Buffer.concat([bin, Buffer.alloc((4 - (bin.length % 4)) % 4, 0)]);

  const total = 12 + 8 + jsonChunk.length + 8 + binChunk.length;
  const head = Buffer.alloc(12);
  head.writeUInt32LE(MAGIC, 0);
  head.writeUInt32LE(2, 4);
  head.writeUInt32LE(total, 8);

  const jsonHead = Buffer.alloc(8);
  jsonHead.writeUInt32LE(jsonChunk.length, 0);
  jsonHead.writeUInt32LE(CHUNK_JSON, 4);

  const binHead = Buffer.alloc(8);
  binHead.writeUInt32LE(binChunk.length, 0);
  binHead.writeUInt32LE(CHUNK_BIN, 4);

  return Buffer.concat([head, jsonHead, jsonChunk, binHead, binChunk]);
}

/// One accessor, packed with no padding between its elements.
function accessorBytes(json, bin, index) {
  const accessor = json.accessors[index];
  const view = json.bufferViews[accessor.bufferView];
  const parts = COUNT[accessor.type];
  const size = SIZE[accessor.componentType];
  const packed = parts * size;
  const stride = view.byteStride || packed;
  const start = (view.byteOffset || 0) + (accessor.byteOffset || 0);
  if (stride === packed) {
    return Buffer.from(bin.subarray(start, start + accessor.count * packed));
  }
  const data = new DataView(bin.buffer, bin.byteOffset, bin.byteLength);
  const out = Buffer.alloc(accessor.count * packed);
  for (let i = 0; i < accessor.count; i += 1) {
    for (let part = 0; part < parts; part += 1) {
      const at = start + i * stride + part * size;
      const to = i * packed + part * size;
      if (size === 4) {
        out.writeUInt32LE(data.getUint32(at, true), to);
      } else if (size === 2) {
        out.writeUInt16LE(data.getUint16(at, true), to);
      } else {
        out[to] = data.getUint8(at);
      }
    }
  }
  return out;
}

/// The small .glb: no texture coordinates, positions as int16, one clean
/// binary chunk. The triangles, the normals, the colours and the groups are the
/// same as the file it came from.
function compact(glb) {
  const { json, bin } = read(glb);
  const next = JSON.parse(JSON.stringify(json));

  // Every attribute the viewer does not read goes. The viewer reads POSITION,
  // NORMAL and the indices, and nothing else.
  const gone = new Set();
  next.meshes.forEach((mesh) => {
    mesh.primitives.forEach((primitive) => {
      Object.keys(primitive.attributes).forEach((name) => {
        if (name !== "POSITION" && name !== "NORMAL") {
          gone.add(primitive.attributes[name]);
          delete primitive.attributes[name];
        }
      });
    });
  });

  // One scale for the whole part: its longest side, in 16 bits.
  let low = [Infinity, Infinity, Infinity];
  let high = [-Infinity, -Infinity, -Infinity];
  next.meshes.forEach((mesh) => {
    mesh.primitives.forEach((primitive) => {
      const accessor = next.accessors[primitive.attributes.POSITION];
      if (!accessor || !accessor.min || !accessor.max) {
        throw new Error("models: a position accessor has no box");
      }
      for (let axis = 0; axis < 3; axis += 1) {
        low[axis] = Math.min(low[axis], accessor.min[axis]);
        high[axis] = Math.max(high[axis], accessor.max[axis]);
      }
    });
  });
  const span = Math.max(high[0] - low[0], high[1] - low[1], high[2] - low[2], 1e-6);
  const step = span / 65534;
  const offset = [0, 1, 2].map((axis) => (high[axis] + low[axis]) / 2);
  const isPosition = (index) =>
    json.meshes.some((mesh) =>
      mesh.primitives.some((primitive) => primitive.attributes.POSITION === index)
    );

  // One view per accessor that stays, renumbered from zero.
  const views = [];
  const accessors = [];
  const map = new Map();
  const chunks = [];
  let cursor = 0;

  const addView = (source, bytes) => {
    const view = { buffer: 0, byteOffset: cursor, byteLength: bytes.length };
    if (source.target !== undefined) {
      view.target = source.target;
    }
    views.push(view);
    chunks.push(bytes);
    const pad = (4 - (bytes.length % 4)) % 4;
    if (pad) {
      chunks.push(Buffer.alloc(pad));
    }
    cursor += bytes.length + pad;
    return views.length - 1;
  };

  json.accessors.forEach((accessor, index) => {
    if (gone.has(index)) {
      return;
    }
    const copy = Object.assign({}, accessor);
    let bytes;
    if (isPosition(index) && accessor.componentType === 5126) {
      const count = accessor.count;
      const packed = accessorBytes(json, bin, index);
      const data = new DataView(packed.buffer, packed.byteOffset, packed.byteLength);
      bytes = Buffer.alloc(count * 6);
      for (let i = 0; i < count * 3; i += 1) {
        const value = Math.round((data.getFloat32(i * 4, true) - offset[i % 3]) / step);
        bytes.writeInt16LE(Math.max(-32767, Math.min(32767, value)), i * 2);
      }
      copy.componentType = 5122;
      copy.byteOffset = 0;
      copy.normalized = false;
      copy.min = [0, 1, 2].map((axis) =>
        Math.round((accessor.min[axis] - offset[axis]) / step)
      );
      copy.max = [0, 1, 2].map((axis) =>
        Math.round((accessor.max[axis] - offset[axis]) / step)
      );
    } else {
      bytes = accessorBytes(json, bin, index);
      copy.byteOffset = 0;
    }
    copy.bufferView = addView(json.bufferViews[accessor.bufferView], bytes);
    accessors.push(copy);
    map.set(index, accessors.length - 1);
  });

  next.accessors = accessors;
  next.bufferViews = views;
  next.buffers = [{ byteLength: cursor }];
  next.meshes.forEach((mesh) => {
    mesh.primitives.forEach((primitive) => {
      Object.keys(primitive.attributes).forEach((name) => {
        primitive.attributes[name] = map.get(primitive.attributes[name]);
      });
      if (primitive.indices !== undefined) {
        primitive.indices = map.get(primitive.indices);
      }
    });
  });
  next.nodes.forEach((node) => {
    delete node.matrix;
    node.scale = [step, step, step];
    node.translation = [offset[0], offset[1], offset[2]];
  });
  next.extensionsUsed = ["KHR_mesh_quantization"];

  return write(next, Buffer.concat(chunks).subarray(0, cursor));
}

/// Read an accessor as plain number arrays for the LOD pass.
function accessorNumbers(json, bin, index) {
  const accessor = json.accessors[index];
  const view = json.bufferViews[accessor.bufferView];
  const components = COUNT[accessor.type];
  const size = SIZE[accessor.componentType];
  const packed = components * size;
  const stride = view.byteStride || packed;
  const start = (view.byteOffset || 0) + (accessor.byteOffset || 0);
  const data = new DataView(bin.buffer, bin.byteOffset, bin.byteLength);
  const out = [];
  for (let i = 0; i < accessor.count; i += 1) {
    const item = [];
    for (let part = 0; part < components; part += 1) {
      const at = start + i * stride + part * size;
      let value;
      if (accessor.componentType === 5126) {
        value = data.getFloat32(at, true);
      } else if (accessor.componentType === 5123) {
        value = data.getUint16(at, true);
      } else if (accessor.componentType === 5125) {
        value = data.getUint32(at, true);
      } else if (accessor.componentType === 5121) {
        value = data.getUint8(at);
      } else if (accessor.componentType === 5120) {
        value = data.getInt8(at);
      } else {
        value = data.getInt16(at, true);
      }
      item.push(value);
    }
    out.push(item);
  }
  return out;
}

/// A smaller, coarser copy of a compacted model for the offline page.
///
/// The page has a 1 MB size budget, so the 60 full GLBs cannot all go into it
/// verbatim. This welds vertices into a grid (`cells` cells on the longest
/// axis, proportionally fewer on the other axes, at least two on every axis
/// with width), keeps one averaged vertex and normal per cell, drops
/// degenerate and duplicate triangles, restores each primitive's original
/// bounding box so the mounting face stays exact, and keeps only the
/// materials' flat colours. The files on disk are not changed.
function lod(glb, cells) {
  const { json, bin } = read(glb);
  if (!json.meshes) {
    return glb;
  }
  const chunks = [];
  const views = [];
  const accessors = [];
  let cursor = 0;

  const addView = (bytes, target) => {
    const view = { buffer: 0, byteOffset: cursor, byteLength: bytes.length };
    if (target !== undefined) {
      view.target = target;
    }
    views.push(view);
    chunks.push(bytes);
    const pad = (4 - (bytes.length % 4)) % 4;
    if (pad) {
      chunks.push(Buffer.alloc(pad));
    }
    cursor += bytes.length + pad;
    return views.length - 1;
  };
  const addAccessor = (bytes, componentType, type, count, min, max, target) => {
    const accessor = {
      bufferView: addView(bytes, target),
      componentType,
      count,
      type,
    };
    if (min) {
      accessor.min = min;
    }
    if (max) {
      accessor.max = max;
    }
    accessors.push(accessor);
    return accessors.length - 1;
  };
  const meshes = json.meshes.map((mesh) => {
    const primitives = [];
    mesh.primitives.forEach((primitive) => {
      if (primitive.attributes.POSITION === undefined) {
        primitives.push(primitive);
        return;
      }
      const positions = accessorNumbers(json, bin, primitive.attributes.POSITION);
      const normals =
        primitive.attributes.NORMAL === undefined
          ? null
          : accessorNumbers(json, bin, primitive.attributes.NORMAL);
      const indices =
        primitive.indices === undefined
          ? null
          : accessorNumbers(json, bin, primitive.indices).map((item) => item[0]);
      const low = [Infinity, Infinity, Infinity];
      const high = [-Infinity, -Infinity, -Infinity];
      positions.forEach((p) => {
        for (let axis = 0; axis < 3; axis += 1) {
          low[axis] = Math.min(low[axis], p[axis]);
          high[axis] = Math.max(high[axis], p[axis]);
        }
      });
      const spans = [high[0] - low[0], high[1] - low[1], high[2] - low[2]];
      const maxSpan = Math.max(spans[0], spans[1], spans[2]) || 1;
      // Keep at least two cells on every axis that has width, so thin parts
      // (discs, rails, blades) keep their end caps instead of collapsing.
      const cellCounts = spans.map((value) =>
        value > 0 ? Math.max(2, Math.min(cells, Math.round((cells * value) / maxSpan))) : 1,
      );
      const cellSize = spans.map((value, axis) =>
        value > 0 ? value / cellCounts[axis] : 1,
      );
      const cellOf = (point, axis) =>
        Math.min(
          cellCounts[axis] - 1,
          Math.max(0, Math.floor((point[axis] - low[axis]) / cellSize[axis])),
        );
      const keys = new Map();
      const clusters = [];
      const vertexCell = new Map();
      positions.forEach((p, index) => {
        const key = cellOf(p, 0) + "," + cellOf(p, 1) + "," + cellOf(p, 2);
        let at = keys.get(key);
        if (at === undefined) {
          at = clusters.length;
          keys.set(key, at);
          clusters.push({ position: [0, 0, 0], normal: [0, 0, 0], count: 0 });
        }
        vertexCell.set(index, at);
        const cluster = clusters[at];
        for (let axis = 0; axis < 3; axis += 1) {
          cluster.position[axis] += p[axis];
          if (normals) {
            cluster.normal[axis] += normals[index][axis];
          }
        }
        cluster.count += 1;
      });
      clusters.forEach((cluster) => {
        for (let axis = 0; axis < 3; axis += 1) {
          cluster.position[axis] /= cluster.count;
        }
        const length =
          Math.hypot(cluster.normal[0], cluster.normal[1], cluster.normal[2]) || 1;
        for (let axis = 0; axis < 3; axis += 1) {
          cluster.normal[axis] /= length;
        }
      });
      const triangles = [];
      const seen = new Set();
      const sourceCount = indices ? indices.length : positions.length;
      for (let at = 0; at < sourceCount; at += 3) {
        const a = vertexCell.get(indices ? indices[at] : at);
        const b = vertexCell.get(indices ? indices[at + 1] : at + 1);
        const c = vertexCell.get(indices ? indices[at + 2] : at + 2);
        if (a === b || b === c || a === c) {
          continue;
        }
        const key = [a, b, c].sort((left, right) => left - right).join(",");
        if (seen.has(key)) {
          continue;
        }
        seen.add(key);
        triangles.push([a, b, c]);
      }
      if (!triangles.length) {
        return;
      }
      const used = new Set();
      triangles.forEach((triangle) => triangle.forEach((index) => used.add(index)));
      const order = [...used].sort((left, right) => left - right);
      const remap = new Map(order.map((index, next) => [index, next]));
      const nextPositions = order.map((index) => clusters[index].position.slice());
      const nextNormals = order.map((index) => clusters[index].normal.slice());
      const newLow = [Infinity, Infinity, Infinity];
      const newHigh = [-Infinity, -Infinity, -Infinity];
      nextPositions.forEach((p) => {
        for (let axis = 0; axis < 3; axis += 1) {
          newLow[axis] = Math.min(newLow[axis], p[axis]);
          newHigh[axis] = Math.max(newHigh[axis], p[axis]);
        }
      });
      nextPositions.forEach((p) => {
        for (let axis = 0; axis < 3; axis += 1) {
          const nextSpan = newHigh[axis] - newLow[axis];
          const oldSpan = high[axis] - low[axis];
          if (nextSpan > 0 && oldSpan > 0) {
            p[axis] = low[axis] + ((p[axis] - newLow[axis]) / nextSpan) * oldSpan;
          }
        }
      });
      const packedPositions = Buffer.alloc(nextPositions.length * 6);
      const packedLow = [32767, 32767, 32767];
      const packedHigh = [-32768, -32768, -32768];
      nextPositions.forEach((p, index) => {
        for (let axis = 0; axis < 3; axis += 1) {
          const value = Math.max(-32768, Math.min(32767, Math.round(p[axis])));
          packedPositions.writeInt16LE(value, (index * 3 + axis) * 2);
          packedLow[axis] = Math.min(packedLow[axis], value);
          packedHigh[axis] = Math.max(packedHigh[axis], value);
        }
      });
      const attributes = {
        POSITION: addAccessor(
          packedPositions,
          5122,
          "VEC3",
          nextPositions.length,
          packedLow,
          packedHigh,
          34962,
        ),
      };
      if (normals) {
        const packedNormals = Buffer.alloc(nextNormals.length * 12);
        nextNormals.forEach((n, index) => {
          for (let axis = 0; axis < 3; axis += 1) {
            packedNormals.writeFloatLE(n[axis], (index * 3 + axis) * 4);
          }
        });
        attributes.NORMAL = addAccessor(
          packedNormals,
          5126,
          "VEC3",
          nextNormals.length,
          undefined,
          undefined,
          34962,
        );
      }
      const wide = nextPositions.length > 65535;
      const packedIndices = Buffer.alloc(triangles.length * 3 * (wide ? 4 : 2));
      let at = 0;
      triangles.forEach((triangle) => {
        triangle.forEach((vertex) => {
          const value = remap.get(vertex);
          if (wide) {
            packedIndices.writeUInt32LE(value, at);
            at += 4;
          } else {
            packedIndices.writeUInt16LE(value, at);
            at += 2;
          }
        });
      });
      const next = {
        attributes,
        indices: addAccessor(
          packedIndices,
          wide ? 5125 : 5123,
          "SCALAR",
          triangles.length * 3,
          undefined,
          undefined,
          34963,
        ),
      };
      if (primitive.material !== undefined) {
        next.material = primitive.material;
      }
      primitives.push(next);
    });
    return { primitives };
  });

  const next = {
    asset: { version: "2.0" },
    scene: 0,
    scenes: json.scenes || [{ nodes: json.nodes.map((_, index) => index) }],
    nodes: json.nodes.map((node) => ({
      name: node.name,
      mesh: node.mesh,
      scale: node.scale,
      translation: node.translation,
    })),
    meshes,
    accessors,
    bufferViews: views,
    buffers: [{ byteLength: cursor }],
  };
  if (json.materials) {
    next.materials = json.materials.map((material) => ({
      pbrMetallicRoughness: {
        baseColorFactor:
          (material.pbrMetallicRoughness &&
            material.pbrMetallicRoughness.baseColorFactor) || [0.62, 0.63, 0.66],
      },
    }));
  }
  return write(next, Buffer.concat(chunks).subarray(0, cursor));
}

module.exports = { compact, lod, read, write };
