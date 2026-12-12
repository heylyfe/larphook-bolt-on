/* Bolt-On 3D viewer: a stand-in gun with the mod's real part models.
 *
 * One self-contained file, no libraries and no network. It parses the shipped
 * .glb files by hand, draws them with WebGL 1, and reports where each mount is
 * on the screen so the page can put a plus sign over it.
 *
 *   var viewer = BoltOnViewer.create(canvas, { models: { "muzzle.suppressor": base64 } });
 *   viewer.setParts({ muzzle: "muzzle.suppressor" });
 *   var point = viewer.project("muzzle");
 *
 * The gun is a stand-in: LarpHook has no gun meshes yet, so it is drawn from
 * boxes and cylinders around the same mounts the mod's parts snap onto.
 */

(function (root) {
  "use strict";

  // ---- Small matrix helpers. Matrices are column major, as WebGL wants.

  function mat4Identity() {
    return new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
  }

  // a * b
  function mat4Multiply(a, b) {
    var out = new Float32Array(16);
    for (var col = 0; col < 4; col++) {
      for (var row = 0; row < 4; row++) {
        out[col * 4 + row] =
          a[row] * b[col * 4] +
          a[4 + row] * b[col * 4 + 1] +
          a[8 + row] * b[col * 4 + 2] +
          a[12 + row] * b[col * 4 + 3];
      }
    }
    return out;
  }

  function mat4Translate(x, y, z) {
    var out = mat4Identity();
    out[12] = x;
    out[13] = y;
    out[14] = z;
    return out;
  }

  function mat4Scale(x, y, z) {
    var out = mat4Identity();
    out[0] = x;
    out[5] = y;
    out[10] = z;
    return out;
  }

  function mat4RotateZ(angle) {
    var out = mat4Identity();
    var c = Math.cos(angle);
    var s = Math.sin(angle);
    out[0] = c;
    out[1] = s;
    out[4] = -s;
    out[5] = c;
    return out;
  }

  function mat4RotateX(angle) {
    var out = mat4Identity();
    var c = Math.cos(angle);
    var s = Math.sin(angle);
    out[5] = c;
    out[6] = s;
    out[9] = -s;
    out[10] = c;
    return out;
  }

  function mat4FromQuat(q) {
    var x = q[0];
    var y = q[1];
    var z = q[2];
    var w = q[3];
    var out = mat4Identity();
    out[0] = 1 - 2 * (y * y + z * z);
    out[1] = 2 * (x * y + z * w);
    out[2] = 2 * (x * z - y * w);
    out[4] = 2 * (x * y - z * w);
    out[5] = 1 - 2 * (x * x + z * z);
    out[6] = 2 * (y * z + x * w);
    out[8] = 2 * (x * z + y * w);
    out[9] = 2 * (y * z - x * w);
    out[10] = 1 - 2 * (x * x + y * y);
    return out;
  }

  function mat4Perspective(fovy, aspect, near, far) {
    var f = 1 / Math.tan(fovy / 2);
    var out = new Float32Array(16);
    out[0] = f / aspect;
    out[5] = f;
    out[10] = (far + near) / (near - far);
    out[11] = -1;
    out[14] = (2 * far * near) / (near - far);
    return out;
  }

  function vec3Sub(a, b) {
    return [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
  }

  function vec3Cross(a, b) {
    return [
      a[1] * b[2] - a[2] * b[1],
      a[2] * b[0] - a[0] * b[2],
      a[0] * b[1] - a[1] * b[0]
    ];
  }

  function vec3Normalize(a) {
    var length = Math.sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2]);
    if (!length) {
      return [0, 1, 0];
    }
    return [a[0] / length, a[1] / length, a[2] / length];
  }

  function mat4LookAt(eye, target, up) {
    var z = vec3Normalize(vec3Sub(eye, target));
    var x = vec3Normalize(vec3Cross(up, z));
    var y = vec3Cross(z, x);
    var out = mat4Identity();
    out[0] = x[0];
    out[1] = y[0];
    out[2] = z[0];
    out[4] = x[1];
    out[5] = y[1];
    out[6] = z[1];
    out[8] = x[2];
    out[9] = y[2];
    out[10] = z[2];
    out[12] = -(x[0] * eye[0] + x[1] * eye[1] + x[2] * eye[2]);
    out[13] = -(y[0] * eye[0] + y[1] * eye[1] + y[2] * eye[2]);
    out[14] = -(z[0] * eye[0] + z[1] * eye[1] + z[2] * eye[2]);
    return out;
  }

  function mat3FromMat4(m) {
    return new Float32Array([m[0], m[1], m[2], m[4], m[5], m[6], m[8], m[9], m[10]]);
  }

  function mat3Multiply(a, b) {
    var out = new Float32Array(9);
    for (var col = 0; col < 3; col++) {
      for (var row = 0; row < 3; row++) {
        out[col * 3 + row] =
          a[row] * b[col * 3] +
          a[3 + row] * b[col * 3 + 1] +
          a[6 + row] * b[col * 3 + 2];
      }
    }
    return out;
  }

  // The same, keeping w, so a point can be divided by it.
  function transformClip(m, x, y, z) {
    return [
      m[0] * x + m[4] * y + m[8] * z + m[12],
      m[1] * x + m[5] * y + m[9] * z + m[13],
      m[2] * x + m[6] * y + m[10] * z + m[14],
      m[3] * x + m[7] * y + m[11] * z + m[15]
    ];
  }

  function transformPoint(m, x, y, z) {
    return [
      m[0] * x + m[4] * y + m[8] * z + m[12],
      m[1] * x + m[5] * y + m[9] * z + m[13],
      m[2] * x + m[6] * y + m[10] * z + m[14]
    ];
  }

  function transformNormal(m, x, y, z) {
    return vec3Normalize([
      m[0] * x + m[4] * y + m[8] * z,
      m[1] * x + m[5] * y + m[9] * z,
      m[2] * x + m[6] * y + m[10] * z
    ]);
  }

  // ---- A triangle mesh under construction.

  function newMesh() {
    return {
      positions: [],
      normals: [],
      colors: [],
      indices: [],
      min: [Infinity, Infinity, Infinity],
      max: [-Infinity, -Infinity, -Infinity],
      primitives: 0
    };
  }

  function pushVertex(mesh, matrix, x, y, z, nx, ny, nz, color) {
    var p = transformPoint(matrix, x, y, z);
    var n = transformNormal(matrix, nx, ny, nz);
    mesh.positions.push(p[0], p[1], p[2]);
    mesh.normals.push(n[0], n[1], n[2]);
    mesh.colors.push(color[0], color[1], color[2]);
    for (var axis = 0; axis < 3; axis++) {
      if (p[axis] < mesh.min[axis]) {
        mesh.min[axis] = p[axis];
      }
      if (p[axis] > mesh.max[axis]) {
        mesh.max[axis] = p[axis];
      }
    }
    return mesh.positions.length / 3 - 1;
  }

  function addBox(mesh, matrix, cx, cy, cz, sx, sy, sz, color) {
    var hx = sx / 2;
    var hy = sy / 2;
    var hz = sz / 2;
    var sides = [
      { n: [1, 0, 0], u: [0, 0, 1], ue: hz, v: [0, 1, 0], ve: hy, off: hx },
      { n: [-1, 0, 0], u: [0, 0, -1], ue: hz, v: [0, 1, 0], ve: hy, off: hx },
      { n: [0, 1, 0], u: [1, 0, 0], ue: hx, v: [0, 0, -1], ve: hz, off: hy },
      { n: [0, -1, 0], u: [1, 0, 0], ue: hx, v: [0, 0, 1], ve: hz, off: hy },
      { n: [0, 0, 1], u: [1, 0, 0], ue: hx, v: [0, 1, 0], ve: hy, off: hz },
      { n: [0, 0, -1], u: [-1, 0, 0], ue: hx, v: [0, 1, 0], ve: hy, off: hz }
    ];
    sides.forEach(function (side) {
      var px = cx + side.n[0] * side.off;
      var py = cy + side.n[1] * side.off;
      var pz = cz + side.n[2] * side.off;
      var start = mesh.positions.length / 3;
      [
        [-1, -1],
        [1, -1],
        [1, 1],
        [-1, 1]
      ].forEach(function (corner) {
        pushVertex(
          mesh,
          matrix,
          px + side.u[0] * side.ue * corner[0] + side.v[0] * side.ve * corner[1],
          py + side.u[1] * side.ue * corner[0] + side.v[1] * side.ve * corner[1],
          pz + side.u[2] * side.ue * corner[0] + side.v[2] * side.ve * corner[1],
          side.n[0],
          side.n[1],
          side.n[2],
          color
        );
      });
      mesh.indices.push(start, start + 1, start + 2, start, start + 2, start + 3);
    });
  }

  // A cylinder along X, from x0 to x1, centred on (cy, cz).
  function addCylinder(mesh, matrix, x0, x1, cy, cz, radius, segments, color, caps) {
    var rings = segments + 1;
    var start = mesh.positions.length / 3;
    for (var i = 0; i < rings; i++) {
      var angle = (i / segments) * Math.PI * 2;
      var ny = Math.cos(angle);
      var nz = Math.sin(angle);
      pushVertex(mesh, matrix, x0, cy + ny * radius, cz + nz * radius, 0, ny, nz, color);
      pushVertex(mesh, matrix, x1, cy + ny * radius, cz + nz * radius, 0, ny, nz, color);
    }
    for (var side = 0; side < segments; side++) {
      var a = start + side * 2;
      mesh.indices.push(a, a + 2, a + 1, a + 1, a + 2, a + 3);
    }
    if (caps) {
      [-1, 1].forEach(function (direction) {
        var x = direction < 0 ? x0 : x1;
        var centre = pushVertex(mesh, matrix, x, cy, cz, direction, 0, 0, color);
        var ringStart = mesh.positions.length / 3;
        for (var k = 0; k < rings; k++) {
          var turn = (k / segments) * Math.PI * 2;
          pushVertex(
            mesh,
            matrix,
            x,
            cy + Math.cos(turn) * radius,
            cz + Math.sin(turn) * radius,
            direction,
            0,
            0,
            color
          );
        }
        for (var k2 = 0; k2 < segments; k2++) {
          mesh.indices.push(centre, ringStart + k2, ringStart + k2 + 1);
        }
      });
    }
  }

  // ---- Mount points on the stand-in gun.

  // The shipped models are authored in the same units as the gun: a 0.23 m
  // suppressor, a 0.06 m round. Each one has its origin on the mount, so the
  // viewer places it and does not scale it. That keeps every part true to size.
  var ANCHORS = {
    muzzle: { x: 0.69, y: 0.01, z: 0, follows: "barrel" },
    barrel: { x: 0.34, y: 0.01, z: 0 },
    optic: { x: 0, y: 0.095, z: 0 },
    underbarrel: { x: 0.38, y: -0.05, z: 0 },
    magazine: { x: 0.02, y: -0.045, z: 0 },
    stock: { x: -0.3, y: 0.005, z: 0 },
    ammo: { x: 0.12, y: -0.16, z: 0.03 },
    charm: { x: 0.3, y: -0.05, z: 0, flip: true },
    paint: { x: 0, y: 0, z: 0 }
  };

  // Per family body shapes. The mounts stay put; only the outline changes.
  var BODIES = {
    pistol: { barrelEnd: 0.46, barrelRadius: 0.018, stock: 0, handguard: 0.2 },
    smg: { barrelEnd: 0.56, barrelRadius: 0.016, stock: 0.14, handguard: 0.26 },
    rifle: { barrelEnd: 0.69, barrelRadius: 0.017, stock: 0.22, handguard: 0.36 },
    sniper: { barrelEnd: 0.8, barrelRadius: 0.016, stock: 0.24, handguard: 0.38 },
    lmg: { barrelEnd: 0.72, barrelRadius: 0.021, stock: 0.22, handguard: 0.36 },
    shotgun: { barrelEnd: 0.72, barrelRadius: 0.024, stock: 0.22, handguard: 0.36 }
  };

  var DEFAULT_BODY = [0.205, 0.215, 0.235];
  var METAL = [0.3, 0.31, 0.33];

  // The stand-in gun. A fitted part replaces its stock part, so the barrel,
  // stock and magazine are left out when the page says a part is fitted.
  function buildGun(family, tint, parts) {
    var body = tint || DEFAULT_BODY;
    var dark = [body[0] * 0.7, body[1] * 0.7, body[2] * 0.7];
    var shape = BODIES[family] || BODIES.rifle;
    var mesh = newMesh();
    var unit = mat4Identity();
    parts = parts || {};

    // Receiver, top rail, handguard, lower rail and trigger guard.
    addBox(mesh, unit, -0.03, 0.01, 0, 0.54, 0.12, 0.09, body);
    addBox(mesh, unit, -0.03, 0.0825, 0, 0.46, 0.025, 0.05, dark);
    addBox(mesh, unit, 0.42, 0.0, 0, shape.handguard, 0.095, 0.075, body);
    addBox(mesh, unit, 0.38, -0.05, 0, 0.26, 0.02, 0.05, dark);
    addBox(mesh, unit, -0.14, -0.075, 0, 0.12, 0.018, 0.05, dark);
    addBox(mesh, unit, 0.02, -0.02, 0, 0.1, 0.05, 0.06, dark);

    // Pistol grip.
    addBox(
      mesh,
      mat4Multiply(mat4Translate(-0.22, -0.13, 0), mat4RotateZ(-0.32)),
      0,
      0,
      0,
      0.07,
      0.19,
      0.06,
      dark
    );

    // Stock barrel, unless a barrel part is fitted.
    if (!parts.barrel) {
      addCylinder(mesh, unit, 0.34, shape.barrelEnd, 0.01, 0, shape.barrelRadius, 18, METAL, true);
      addCylinder(
        mesh,
        unit,
        shape.barrelEnd - 0.02,
        shape.barrelEnd + 0.01,
        0.01,
        0,
        shape.barrelRadius * 1.6,
        18,
        METAL,
        true
      );
      if (family === "shotgun") {
        addCylinder(mesh, unit, 0.34, shape.barrelEnd - 0.06, -0.03, 0, 0.016, 14, METAL, true);
      }
    }

    // Stock, unless a stock part is fitted.
    if (!parts.stock && shape.stock > 0) {
      addBox(mesh, unit, -0.3 - shape.stock / 2, 0.005, 0, shape.stock, 0.1, 0.05, body);
      addBox(mesh, unit, -0.3 - shape.stock, 0.01, 0, 0.03, 0.12, 0.06, dark);
    }

    // Stock magazine, unless a magazine part is fitted.
    if (!parts.magazine) {
      addBox(
        mesh,
        mat4Multiply(mat4Translate(0.02, -0.095, 0), mat4RotateZ(0.08)),
        0,
        0,
        0,
        0.035,
        0.1,
        0.05,
        dark
      );
    }

    // Bipod legs on the LMG, so the family reads at a glance.
    if (family === "lmg" && !parts.underbarrel) {
      addBox(
        mesh,
        mat4Multiply(mat4Translate(0.44, -0.14, 0.03), mat4RotateZ(0.5)),
        0,
        0,
        0,
        0.02,
        0.2,
        0.02,
        METAL
      );
      addBox(
        mesh,
        mat4Multiply(mat4Translate(0.44, -0.14, -0.03), mat4RotateZ(0.5)),
        0,
        0,
        0,
        0.02,
        0.2,
        0.02,
        METAL
      );
    }
    return mesh;
  }

  // ---- GLB parsing.

  var GLB_MAGIC = 0x46546c67;
  var CHUNK_JSON = 0x4e4f534a;
  var CHUNK_BIN = 0x004e4942;
  var COMPONENT_SIZE = { 5120: 1, 5121: 1, 5122: 2, 5123: 2, 5125: 4, 5126: 4 };
  var TYPE_COMPONENTS = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4, MAT4: 16 };

  function toBytes(source) {
    if (source instanceof Uint8Array) {
      return source;
    }
    if (source instanceof ArrayBuffer) {
      return new Uint8Array(source);
    }
    if (source && source.buffer instanceof ArrayBuffer) {
      return new Uint8Array(source.buffer, source.byteOffset || 0, source.byteLength);
    }
    throw new Error("viewer: the model is not bytes");
  }

  function readAccessor(gltf, bin, index) {
    var accessor = gltf.accessors[index];
    var view = gltf.bufferViews[accessor.bufferView];
    var components = TYPE_COMPONENTS[accessor.type];
    var size = COMPONENT_SIZE[accessor.componentType];
    if (!components || !size) {
      throw new Error("viewer: unsupported accessor " + accessor.type);
    }
    var packed = size * components;
    var stride = view.byteStride || packed;
    var start = (view.byteOffset || 0) + (accessor.byteOffset || 0);
    var out = new Float32Array(accessor.count * components);
    var data = new DataView(bin.buffer, bin.byteOffset, bin.byteLength);
    for (var i = 0; i < accessor.count; i++) {
      var at = start + i * stride;
      for (var part = 0; part < components; part++) {
        var offset = at + part * size;
        var value;
        if (accessor.componentType === 5126) {
          value = data.getFloat32(offset, true);
        } else if (accessor.componentType === 5123) {
          value = data.getUint16(offset, true);
        } else if (accessor.componentType === 5125) {
          value = data.getUint32(offset, true);
        } else if (accessor.componentType === 5121) {
          value = data.getUint8(offset);
        } else {
          value = data.getInt16(offset, true);
        }
        out[i * components + part] = value;
      }
    }
    return out;
  }

  function readIndices(gltf, bin, accessorIndex) {
    var values = readAccessor(gltf, bin, accessorIndex);
    var out = new Uint32Array(values.length);
    for (var i = 0; i < values.length; i++) {
      out[i] = values[i];
    }
    return out;
  }

  function nodeMatrix(node) {
    if (node.matrix) {
      return new Float32Array(node.matrix);
    }
    var matrix = mat4Identity();
    if (node.rotation) {
      matrix = mat4FromQuat(node.rotation);
    }
    if (node.scale) {
      matrix = mat4Multiply(matrix, mat4Scale(node.scale[0], node.scale[1], node.scale[2]));
    }
    if (node.translation) {
      matrix = mat4Multiply(
        mat4Translate(node.translation[0], node.translation[1], node.translation[2]),
        matrix
      );
    }
    return matrix;
  }

  function materialColor(gltf, index) {
    var material = gltf.materials && gltf.materials[index];
    var factor =
      material && material.pbrMetallicRoughness
        ? material.pbrMetallicRoughness.baseColorFactor
        : null;
    if (!factor) {
      return [0.62, 0.63, 0.66];
    }
    return [factor[0], factor[1], factor[2]];
  }

  function addPrimitive(mesh, gltf, bin, primitive, matrix) {
    if (!primitive.attributes || primitive.attributes.POSITION === undefined) {
      return;
    }
    var positions = readAccessor(gltf, bin, primitive.attributes.POSITION);
    var normals =
      primitive.attributes.NORMAL === undefined
        ? null
        : readAccessor(gltf, bin, primitive.attributes.NORMAL);
    var indices =
      primitive.indices === undefined
        ? null
        : readIndices(gltf, bin, primitive.indices);
    var color = materialColor(gltf, primitive.material);
    var count = positions.length / 3;
    var start = mesh.positions.length / 3;

    for (var i = 0; i < count; i++) {
      var nx;
      var ny;
      var nz;
      if (normals) {
        nx = normals[i * 3];
        ny = normals[i * 3 + 1];
        nz = normals[i * 3 + 2];
      } else {
        nx = 0;
        ny = 1;
        nz = 0;
      }
      pushVertex(
        mesh,
        matrix,
        positions[i * 3],
        positions[i * 3 + 1],
        positions[i * 3 + 2],
        nx,
        ny,
        nz,
        color
      );
    }

    if (indices) {
      for (var k = 0; k < indices.length; k += 3) {
        mesh.indices.push(start + indices[k], start + indices[k + 1], start + indices[k + 2]);
      }
    } else {
      for (var v = 0; v + 2 < count; v += 3) {
        mesh.indices.push(start + v, start + v + 1, start + v + 2);
      }
    }
    mesh.primitives += 1;
  }

  function addNode(mesh, gltf, bin, nodeIndex, parent) {
    var node = gltf.nodes[nodeIndex];
    if (!node) {
      return;
    }
    var matrix = mat4Multiply(parent, nodeMatrix(node));
    if (node.mesh !== undefined) {
      var model = gltf.meshes[node.mesh];
      (model.primitives || []).forEach(function (primitive) {
        addPrimitive(mesh, gltf, bin, primitive, matrix);
      });
    }
    (node.children || []).forEach(function (child) {
      addNode(mesh, gltf, bin, child, matrix);
    });
  }

  /**
   * Parse a GLB file into one drawable mesh.
   * Takes an ArrayBuffer, a Uint8Array or a base64 string.
   */
  function parseGlb(source) {
    var bytes = toBytes(typeof source === "string" ? base64Bytes(source) : source);
    var view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    if (bytes.byteLength < 20 || view.getUint32(0, true) !== GLB_MAGIC) {
      throw new Error("viewer: not a GLB file");
    }
    var version = view.getUint32(4, true);
    if (version !== 2) {
      throw new Error("viewer: GLB version " + version + ", expected 2");
    }
    var gltf = null;
    var bin = null;
    var offset = 12;
    while (offset + 8 <= bytes.byteLength) {
      var length = view.getUint32(offset, true);
      var type = view.getUint32(offset + 4, true);
      var body = bytes.subarray(offset + 8, offset + 8 + length);
      if (type === CHUNK_JSON) {
        gltf = JSON.parse(new TextDecoder("utf-8").decode(body));
      } else if (type === CHUNK_BIN) {
        bin = body;
      }
      offset += 8 + length + ((4 - (length % 4)) % 4);
    }
    if (!gltf) {
      throw new Error("viewer: GLB has no JSON chunk");
    }
    if (!bin) {
      bin = new Uint8Array(0);
    }

    var mesh = newMesh();
    var scene = gltf.scenes && gltf.scenes[gltf.scene === undefined ? 0 : gltf.scene];
    var roots = scene && scene.nodes ? scene.nodes : gltf.nodes ? gltf.nodes.map(function (_, i) {
      return i;
    }) : [];
    roots.forEach(function (nodeIndex) {
      addNode(mesh, gltf, bin, nodeIndex, mat4Identity());
    });
    if (!mesh.indices.length) {
      throw new Error("viewer: the model has no triangles");
    }
    if (mesh.positions.length / 3 > 65535) {
      throw new Error("viewer: the model has too many vertices for this viewer");
    }
    return {
      positions: mesh.positions,
      normals: mesh.normals,
      colors: mesh.colors,
      indices: mesh.indices,
      min: mesh.min,
      max: mesh.max,
      primitives: mesh.primitives,
      triangles: mesh.indices.length / 3
    };
  }

  function base64Bytes(text) {
    if (typeof atob === "function") {
      var raw = atob(text);
      var out = new Uint8Array(raw.length);
      for (var i = 0; i < raw.length; i++) {
        out[i] = raw.charCodeAt(i);
      }
      return out;
    }
    var binary = root.Buffer ? root.Buffer.from(text, "base64") : null;
    if (!binary) {
      throw new Error("viewer: no way to read base64 here");
    }
    return new Uint8Array(binary);
  }

  // ---- WebGL drawing.

  var VERTEX_SHADER = [
    "attribute vec3 aPos;",
    "attribute vec3 aNormal;",
    "attribute vec3 aColor;",
    "uniform mat4 uProj;",
    "uniform mat4 uView;",
    "uniform mat4 uModel;",
    "uniform mat3 uNormal;",
    "varying vec3 vNormal;",
    "varying vec3 vColor;",
    "varying vec3 vEye;",
    "void main() {",
    "  vec4 world = uModel * vec4(aPos, 1.0);",
    "  vec4 eye = uView * world;",
    "  vEye = eye.xyz;",
    "  vNormal = uNormal * aNormal;",
    "  vColor = aColor;",
    "  gl_Position = uProj * eye;",
    "}"
  ].join("\n");

  var FRAGMENT_SHADER = [
    "precision mediump float;",
    "varying vec3 vNormal;",
    "varying vec3 vColor;",
    "varying vec3 vEye;",
    "void main() {",
    "  vec3 n = normalize(vNormal);",
    "  vec3 light = normalize(vec3(-0.35, 0.75, 0.6));",
    "  float diffuse = max(dot(n, light), 0.0);",
    "  float fill = max(dot(n, normalize(vec3(0.6, -0.2, 0.7))), 0.0) * 0.25;",
    "  float rim = pow(1.0 - abs(dot(n, normalize(-vEye))), 3.0) * 0.35;",
    "  vec3 color = vColor * (0.42 + 0.72 * diffuse + fill);",
    "  color += vec3(0.55, 0.65, 0.78) * rim;",
    "  gl_FragColor = vec4(color, 1.0);",
    "}"
  ].join("\n");

  function compile(gl, type, source) {
    var shader = gl.createShader(type);
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
      throw new Error("viewer: shader error: " + gl.getShaderInfoLog(shader));
    }
    return shader;
  }

  function create(canvas, options) {
    options = options || {};
    if (!canvas || typeof canvas.getContext !== "function") {
      throw new Error("viewer: no canvas");
    }
    var gl = canvas.getContext("webgl", { antialias: true, alpha: true, depth: true });
    if (!gl) {
      throw new Error("viewer: this browser has no WebGL");
    }

    var program = gl.createProgram();
    gl.attachShader(program, compile(gl, gl.VERTEX_SHADER, VERTEX_SHADER));
    gl.attachShader(program, compile(gl, gl.FRAGMENT_SHADER, FRAGMENT_SHADER));
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      throw new Error("viewer: link error: " + gl.getProgramInfoLog(program));
    }
    gl.useProgram(program);

    var attrs = {
      pos: gl.getAttribLocation(program, "aPos"),
      normal: gl.getAttribLocation(program, "aNormal"),
      color: gl.getAttribLocation(program, "aColor")
    };
    var uniforms = {
      proj: gl.getUniformLocation(program, "uProj"),
      view: gl.getUniformLocation(program, "uView"),
      model: gl.getUniformLocation(program, "uModel"),
      normal: gl.getUniformLocation(program, "uNormal")
    };
    gl.enableVertexAttribArray(attrs.pos);
    gl.enableVertexAttribArray(attrs.normal);
    gl.enableVertexAttribArray(attrs.color);
    gl.enable(gl.DEPTH_TEST);
    gl.disable(gl.CULL_FACE);
    gl.clearColor(0, 0, 0, 0);

    var state = {
      canvas: canvas,
      gl: gl,
      program: program,
      attrs: attrs,
      uniforms: uniforms,
      yaw: -0.55,
      pitch: 0.22,
      zoomLevel: 1,
      cssWidth: canvas.clientWidth || canvas.width || 640,
      cssHeight: canvas.clientHeight || canvas.height || 360,
      dpr: 1,
      proj: mat4Identity(),
      view: mat4Identity(),
      frame: 0,
      dirty: true,
      triangles: 0,
      family: options.family || "rifle",
      paint: options.paint || null,
      tint: null,
      parts: {},
      models: {},
      parsed: 0
    };

    var raf =
      root.requestAnimationFrame ||
      function (callback) {
        callback();
        return 0;
      };

    function upload(mesh) {
      if (mesh.gpu) {
        return mesh.gpu;
      }
      var count = mesh.positions.length / 3;
      var data = new Float32Array(count * 9);
      for (var i = 0; i < count; i++) {
        var at = i * 9;
        data[at] = mesh.positions[i * 3];
        data[at + 1] = mesh.positions[i * 3 + 1];
        data[at + 2] = mesh.positions[i * 3 + 2];
        data[at + 3] = mesh.normals[i * 3];
        data[at + 4] = mesh.normals[i * 3 + 1];
        data[at + 5] = mesh.normals[i * 3 + 2];
        data[at + 6] = mesh.colors[i * 3];
        data[at + 7] = mesh.colors[i * 3 + 1];
        data[at + 8] = mesh.colors[i * 3 + 2];
      }
      var vertexBuffer = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, vertexBuffer);
      gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
      var indexBuffer = gl.createBuffer();
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, indexBuffer);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint16Array(mesh.indices), gl.STATIC_DRAW);
      mesh.gpu = {
        vertex: vertexBuffer,
        index: indexBuffer,
        count: mesh.indices.length
      };
      return mesh.gpu;
    }

    function drawMesh(mesh, modelMatrix) {
      var buffer = upload(mesh);
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer.vertex);
      var stride = 9 * 4;
      gl.vertexAttribPointer(attrs.pos, 3, gl.FLOAT, false, stride, 0);
      gl.vertexAttribPointer(attrs.normal, 3, gl.FLOAT, false, stride, 12);
      gl.vertexAttribPointer(attrs.color, 3, gl.FLOAT, false, stride, 24);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, buffer.index);
      gl.uniformMatrix4fv(uniforms.model, false, modelMatrix);
      var normalMatrix = mat3Multiply(mat3FromMat4(state.view), mat3FromMat4(modelMatrix));
      gl.uniformMatrix3fv(uniforms.normal, false, normalMatrix);
      gl.drawElements(gl.TRIANGLES, buffer.count, gl.UNSIGNED_SHORT, 0);
      state.triangles += buffer.count / 3;
    }

    // The barrel part sets where the barrel ends, so the muzzle follows it.
    function barrelEnd() {
      var mesh = state.parts.barrel ? state.models[state.parts.barrel] : null;
      if (!mesh) {
        return (BODIES[state.family] || BODIES.rifle).barrelEnd;
      }
      return ANCHORS.barrel.x + (mesh.max[0] - mesh.min[0]);
    }

    function mountPoint(slot) {
      var anchor = ANCHORS[slot];
      if (!anchor) {
        return null;
      }
      if (slot === "muzzle") {
        return { x: barrelEnd(), y: anchor.y, z: anchor.z };
      }
      return { x: anchor.x, y: anchor.y, z: anchor.z };
    }

    function modelMatrixFor(slot) {
      var id = state.parts[slot];
      var mesh = id ? state.models[id] : null;
      var point = mountPoint(slot);
      var anchor = ANCHORS[slot];
      if (!mesh || !point) {
        return null;
      }
      var matrix = mat4Translate(point.x, point.y, point.z);
      if (anchor.flip) {
        matrix = mat4Multiply(matrix, mat4RotateZ(Math.PI));
      }
      return matrix;
    }

    function camera() {
      var aspect = state.cssWidth / Math.max(1, state.cssHeight);
      var fov = (42 * Math.PI) / 180;
      var horizontal = 2 * Math.atan(Math.tan(fov / 2) * aspect);
      // The gun is long and flat: fit its half length to the width and its
      // half height to the height, then keep the looser of the two.
      var halfLength = 0.94;
      var halfHeight = 0.4;
      var fitWidth = (halfLength * 1.15) / Math.tan(horizontal / 2);
      var fitHeight = (halfHeight * 1.25) / Math.tan(fov / 2);
      var distance = Math.max(fitHeight, fitWidth) * state.zoomLevel;
      var cos = Math.cos(state.pitch);
      var eye = [
        Math.sin(state.yaw) * cos * distance,
        Math.sin(state.pitch) * distance,
        Math.cos(state.yaw) * cos * distance
      ];
      state.view = mat4LookAt(eye, [0, 0.02, 0], [0, 1, 0]);
      state.proj = mat4Perspective(fov, aspect, 0.05, 40);
    }

    function render() {
      state.dirty = false;
      camera();
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      gl.uniformMatrix4fv(uniforms.proj, false, state.proj);
      gl.uniformMatrix4fv(uniforms.view, false, state.view);
      state.triangles = 0;
      if (state.gun) {
        drawMesh(state.gun, mat4Identity());
      }
      Object.keys(ANCHORS).forEach(function (slot) {
        var matrix = modelMatrixFor(slot);
        if (matrix && state.parts[slot]) {
          drawMesh(state.models[state.parts[slot]], matrix);
        }
      });
    }

    function requestDraw() {
      state.dirty = true;
      if (state.frame) {
        return;
      }
      state.frame = raf(function () {
        state.frame = 0;
        if (state.dirty) {
          render();
        }
      });
    }

    function rebuildGun() {
      if (state.gun && state.gun.gpu) {
        gl.deleteBuffer(state.gun.gpu.vertex);
        gl.deleteBuffer(state.gun.gpu.index);
      }
      state.gun = buildGun(state.family, state.tint, state.parts);
      requestDraw();
    }

    function resize() {
      var dpr = Math.min(root.devicePixelRatio || 1, 2);
      var width = canvas.clientWidth || canvas.width || 640;
      var height = canvas.clientHeight || canvas.height || 360;
      state.cssWidth = width;
      state.cssHeight = height;
      state.dpr = dpr;
      var pixelWidth = Math.max(1, Math.round(width * dpr));
      var pixelHeight = Math.max(1, Math.round(height * dpr));
      if (canvas.width !== pixelWidth || canvas.height !== pixelHeight) {
        canvas.width = pixelWidth;
        canvas.height = pixelHeight;
      }
      requestDraw();
    }

    function setParts(map) {
      state.parts = {};
      Object.keys(map || {}).forEach(function (slot) {
        if (slot !== "paint" && map[slot] && state.models[map[slot]]) {
          state.parts[slot] = map[slot];
        }
      });
      rebuildGun();
    }

    function setPaint(paintId) {
      state.paint = paintId || null;
      var tint = null;
      if (paintId && typeof options.tintFor === "function") {
        tint = options.tintFor(paintId);
      }
      state.tint = tint;
      rebuildGun();
    }

    function setFamily(family) {
      state.family = BODIES[family] ? family : "rifle";
      rebuildGun();
    }

    function project(slot) {
      if (!ANCHORS[slot]) {
        return { x: 0, y: 0, visible: false };
      }
      var point = mountPoint(slot);
      var clip = transformClip(
        mat4Multiply(state.proj, state.view),
        point.x,
        point.y,
        point.z
      );
      if (!(clip[3] > 0)) {
        return { x: 0, y: 0, visible: false };
      }
      var ndc = [clip[0] / clip[3], clip[1] / clip[3], clip[2] / clip[3]];
      return {
        x: (ndc[0] * 0.5 + 0.5) * state.cssWidth,
        y: (0.5 - ndc[1] * 0.5) * state.cssHeight,
        visible:
          Math.abs(ndc[0]) < 1.05 && Math.abs(ndc[1]) < 1.05 && ndc[2] > -1 && ndc[2] < 1
      };
    }

    function orbit(dx, dy) {
      state.yaw -= dx * 0.008;
      state.pitch = Math.max(-0.6, Math.min(1.1, state.pitch + dy * 0.006));
      requestDraw();
    }

    function zoom(steps) {
      state.zoomLevel = Math.max(0.6, Math.min(2.4, state.zoomLevel * (steps > 0 ? 0.92 : 1.09)));
      requestDraw();
    }

    function stats() {
      return { models: state.parsed, triangles: state.triangles };
    }

    // ---- Input: drag to orbit, wheel to zoom.

    var drag = null;
    canvas.addEventListener("pointerdown", function (event) {
      if (event.button !== 0) {
        return;
      }
      drag = { x: event.clientX, y: event.clientY };
      if (canvas.setPointerCapture) {
        canvas.setPointerCapture(event.pointerId);
      }
      canvas.classList.add("dragging");
    });
    canvas.addEventListener("pointermove", function (event) {
      if (!drag) {
        return;
      }
      orbit(event.clientX - drag.x, event.clientY - drag.y);
      drag = { x: event.clientX, y: event.clientY };
    });
    function stopDrag() {
      drag = null;
      canvas.classList.remove("dragging");
    }
    canvas.addEventListener("pointerup", stopDrag);
    canvas.addEventListener("pointercancel", stopDrag);
    canvas.addEventListener("wheel", function (event) {
      event.preventDefault();
      zoom(event.deltaY);
    }, { passive: false });

    if (root.ResizeObserver) {
      new root.ResizeObserver(resize).observe(canvas);
    }

    // ---- Load the models once, then build the gun.

    Object.keys(options.models || {}).forEach(function (id) {
      try {
        state.models[id] = parseGlb(options.models[id]);
        state.parsed += 1;
      } catch (error) {
        if (root.console) {
          root.console.warn("viewer: " + id + ": " + error.message);
        }
      }
    });

    resize();
    rebuildGun();
    if (options.parts) {
      setParts(options.parts);
    }

    return {
      setParts: setParts,
      setPaint: setPaint,
      setFamily: setFamily,
      project: project,
      orbit: orbit,
      zoom: zoom,
      resize: resize,
      render: render,
      stats: stats
    };
  }

  var api = {
    create: create,
    parseGlb: parseGlb,
    anchors: ANCHORS,
    families: Object.keys(BODIES)
  };

  root.BoltOnViewer = api;
  if (typeof module !== "undefined" && module.exports) {
    module.exports = api;
  }
})(typeof window !== "undefined" ? window : globalThis);
