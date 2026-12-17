/* A small Chrome DevTools Protocol client, enough for the loading tests.
 *
 * It finds a Chrome, starts it headless with a debugging port, and speaks the
 * protocol over a WebSocket to one page. No packages: node's net, http and
 * crypto are all it needs, so the same code runs on a runner with only Chrome
 * installed.
 *
 *   const cdp = require("./cdp.js");
 *   const browser = await cdp.launch(cdp.findChrome());
 *   const page = await cdp.openPage(browser);
 *   await page.send("Page.navigate", { url: "file:///..." });
 *   const out = await page.evaluate("1 + 1");
 *   await page.close();
 *   await browser.close();
 */

"use strict";

const { spawn } = require("child_process");
const crypto = require("crypto");
const fs = require("fs");
const http = require("http");
const net = require("net");
const os = require("os");
const path = require("path");

/// The environment first, then the usual Chrome locations and the PATH.
/// Works on Windows, Linux and macOS without `which` or another shell tool.
function findChrome() {
  if (process.env.BOLT_ON_CHROME) {
    return process.env.BOLT_ON_CHROME.replace(/^"(.*)"$/, "$1");
  }

  const candidates = [];
  const windows = process.platform === "win32";
  if (windows) {
    const roots = [
      process.env.PROGRAMFILES,
      process.env["PROGRAMFILES(X86)"],
      process.env.LOCALAPPDATA
    ].filter(Boolean);
    const places = [
      ["Google", "Chrome", "Application", "chrome.exe"],
      ["Microsoft", "Edge", "Application", "msedge.exe"],
      ["Chromium", "Application", "chrome.exe"]
    ];
    for (const root of roots) {
      for (const place of places) {
        candidates.push(path.join(root, ...place));
      }
    }
  } else {
    candidates.push(
      "/usr/bin/google-chrome",
      "/usr/bin/google-chrome-stable",
      "/usr/bin/chromium",
      "/usr/bin/chromium-browser",
      "/usr/local/bin/google-chrome"
    );
  }

  const names = windows
    ? ["chrome", "msedge", "chromium"]
    : ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser"];
  const extensions = windows
    ? (process.env.PATHEXT || ".EXE;.CMD;.BAT;.COM")
        .split(";")
        .filter(Boolean)
        .map((ext) => ext.toLowerCase())
    : [""];
  for (const dir of (process.env.PATH || "").split(path.delimiter)) {
    if (!dir) {
      continue;
    }
    for (const name of names) {
      for (const extension of extensions) {
        candidates.push(path.join(dir, name + extension));
      }
    }
  }

  for (const candidate of candidates) {
    try {
      if (fs.statSync(candidate).isFile()) {
        if (windows) {
          return candidate;
        }
        fs.accessSync(candidate, fs.constants.X_OK);
        return candidate;
      }
    } catch (error) {
      // Not here: try the next place.
    }
  }
  return null;
}

function getJson(port, pathname) {
  return new Promise((resolve, reject) => {
    const request = http.get({ host: "127.0.0.1", port, path: pathname }, (response) => {
      let body = "";
      response.setEncoding("utf8");
      response.on("data", (chunk) => {
        body += chunk;
      });
      response.on("end", () => {
        try {
          resolve(JSON.parse(body));
        } catch (error) {
          reject(new Error("devtools returned no JSON: " + body.slice(0, 120)));
        }
      });
    });
    request.on("error", reject);
  });
}

// ---- One WebSocket, text frames only. The protocol never sends more.

class WebSocket {
  constructor(socket) {
    this.socket = socket;
    this.buffer = Buffer.alloc(0);
    this.fragments = [];
    this.onmessage = null;
    this.onclose = null;
    socket.on("data", (chunk) => this.feed(chunk));
    socket.on("close", () => {
      if (this.onclose) {
        this.onclose();
      }
    });
    socket.on("error", () => {
      if (this.onclose) {
        this.onclose();
      }
    });
  }

  static connect(url) {
    const target = new URL(url);
    return new Promise((resolve, reject) => {
      const socket = net.connect(Number(target.port), target.hostname, () => {
        const key = crypto.randomBytes(16).toString("base64");
        socket.write(
          [
            "GET " + target.pathname + " HTTP/1.1",
            "Host: " + target.host,
            "Upgrade: websocket",
            "Connection: Upgrade",
            "Sec-WebSocket-Key: " + key,
            "Sec-WebSocket-Version: 13",
            "",
            ""
          ].join("\r\n")
        );
        let head = Buffer.alloc(0);
        const onData = (chunk) => {
          head = Buffer.concat([head, chunk]);
          const end = head.indexOf("\r\n\r\n");
          if (end === -1) {
            return;
          }
          socket.removeListener("data", onData);
          const status = head.subarray(0, end).toString("latin1").split("\r\n")[0];
          if (status.indexOf(" 101 ") === -1) {
            reject(new Error("websocket refused: " + status));
            return;
          }
          const rest = head.subarray(end + 4);
          const ws = new WebSocket(socket);
          if (rest.length) {
            ws.feed(rest);
          }
          resolve(ws);
        };
        socket.on("data", onData);
      });
      socket.on("error", reject);
    });
  }

  send(text) {
    const payload = Buffer.from(text, "utf8");
    const mask = crypto.randomBytes(4);
    let header;
    if (payload.length < 126) {
      header = Buffer.from([0x81, 0x80 | payload.length]);
    } else if (payload.length < 65536) {
      header = Buffer.alloc(4);
      header[0] = 0x81;
      header[1] = 0x80 | 126;
      header.writeUInt16BE(payload.length, 2);
    } else {
      header = Buffer.alloc(10);
      header[0] = 0x81;
      header[1] = 0x80 | 127;
      header.writeUInt32BE(0, 2);
      header.writeUInt32BE(payload.length, 6);
    }
    const body = Buffer.from(payload);
    for (let i = 0; i < body.length; i += 1) {
      body[i] ^= mask[i % 4];
    }
    this.socket.write(Buffer.concat([header, mask, body]));
  }

  feed(chunk) {
    this.buffer = Buffer.concat([this.buffer, chunk]);
    for (;;) {
      if (this.buffer.length < 2) {
        return;
      }
      const first = this.buffer[0];
      const second = this.buffer[1];
      const fin = (first & 0x80) !== 0;
      const opcode = first & 0x0f;
      const masked = (second & 0x80) !== 0;
      let length = second & 0x7f;
      let at = 2;
      if (length === 126) {
        if (this.buffer.length < 4) {
          return;
        }
        length = this.buffer.readUInt16BE(2);
        at = 4;
      } else if (length === 127) {
        if (this.buffer.length < 10) {
          return;
        }
        length = Number(this.buffer.readBigUInt64BE(2));
        at = 10;
      }
      const maskAt = masked ? 4 : 0;
      if (this.buffer.length < at + maskAt + length) {
        return;
      }
      let payload = this.buffer.subarray(at + maskAt, at + maskAt + length);
      if (masked) {
        const key = this.buffer.subarray(at, at + 4);
        payload = Buffer.from(payload);
        for (let i = 0; i < payload.length; i += 1) {
          payload[i] ^= key[i % 4];
        }
      }
      this.buffer = this.buffer.subarray(at + maskAt + length);
      if (opcode === 0x8) {
        this.socket.end();
        return;
      }
      if (opcode === 0x9) {
        // Ping: answer with the same payload, unmasked.
        const pong = Buffer.alloc(2);
        pong[0] = 0x8a;
        pong[1] = payload.length;
        this.socket.write(Buffer.concat([pong, payload]));
        continue;
      }
      if (opcode === 0x1 || opcode === 0x0) {
        this.fragments.push(payload);
        if (fin) {
          const text = Buffer.concat(this.fragments).toString("utf8");
          this.fragments = [];
          if (this.onmessage) {
            this.onmessage(text);
          }
        }
      }
    }
  }

  end() {
    this.socket.end();
  }
}

// ---- A page: protocol messages in, results out.

class Page {
  constructor(ws, port) {
    this.ws = ws;
    this.port = port;
    this.nextId = 0;
    this.pending = new Map();
    ws.onmessage = (text) => this.onMessage(text);
  }

  onMessage(text) {
    let message;
    try {
      message = JSON.parse(text);
    } catch (error) {
      return;
    }
    if (!message.id || !this.pending.has(message.id)) {
      return;
    }
    const entry = this.pending.get(message.id);
    this.pending.delete(message.id);
    if (message.error) {
      entry.reject(new Error(message.error.message));
      return;
    }
    entry.resolve(message.result);
  }

  send(method, params) {
    const id = (this.nextId += 1);
    this.ws.send(JSON.stringify({ id, method, params: params || {} }));
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      setTimeout(() => {
        if (this.pending.has(id)) {
          this.pending.delete(id);
          reject(new Error(method + " timed out"));
        }
      }, 60000);
    });
  }

  /// Run an expression in the page. A promise is awaited when asked for.
  async evaluate(expression, awaitPromise) {
    const result = await this.send("Runtime.evaluate", {
      expression,
      awaitPromise: Boolean(awaitPromise),
      returnByValue: true
    });
    if (result.exceptionDetails) {
      throw new Error(
        "page error: " +
          (result.exceptionDetails.exception
            ? result.exceptionDetails.exception.description
            : result.exceptionDetails.text)
      );
    }
    return result.result ? result.result.value : undefined;
  }

  close() {
    this.ws.end();
  }
}

async function launch(chromePath, args) {
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), "bolt-on-cdp-"));
  const child = spawn(
    chromePath,
    [
      "--headless=new",
      "--no-sandbox",
      "--disable-dev-shm-usage",
      "--disable-background-timer-throttling",
      "--disable-renderer-backgrounding",
      "--disable-backgrounding-occluded-windows",
      "--disable-features=CalculateNativeWinOcclusion",
      "--hide-scrollbars",
      "--force-device-scale-factor=1",
      "--remote-debugging-port=0",
      "--user-data-dir=" + profile,
      ...(args || []),
      "about:blank"
    ],
    { stdio: ["ignore", "ignore", "pipe"] }
  );

  const ready = await new Promise((resolve, reject) => {
    let text = "";
    const timer = setTimeout(() => {
      reject(new Error("chrome did not open a debugging port: " + text.slice(-300)));
    }, 30000);
    child.stderr.on("data", (chunk) => {
      text += chunk.toString("utf8");
      const found = text.match(/DevTools listening on ws:\/\/[^\s]+/);
      if (found) {
        clearTimeout(timer);
        resolve(found[0].replace("DevTools listening on ", ""));
      }
    });
    child.on("exit", (code) => {
      clearTimeout(timer);
      reject(new Error("chrome exited with " + code + ": " + text.slice(-300)));
    });
  });

  const port = Number(new URL(ready).port);
  return {
    child,
    port,
    profile,
    async close() {
      const gone = new Promise((done) => {
        const timer = setTimeout(done, 3000);
        child.once("exit", () => {
          clearTimeout(timer);
          done();
        });
      });
      child.kill("SIGKILL");
      await gone;
      // Chrome can still be writing its profile while it exits: try again.
      for (let i = 0; i < 10; i += 1) {
        try {
          fs.rmSync(profile, { recursive: true, force: true });
          return;
        } catch (error) {
          await new Promise((done) => setTimeout(done, 100));
        }
      }
    }
  };
}

async function openPage(browser) {
  let target = null;
  for (let i = 0; i < 40 && !target; i += 1) {
    const list = await getJson(browser.port, "/json/list");
    target = (list || []).filter((entry) => entry.type === "page")[0] || null;
    if (!target) {
      await new Promise((done) => setTimeout(done, 100));
    }
  }
  if (!target) {
    throw new Error("chrome has no page to talk to");
  }
  const ws = await WebSocket.connect(target.webSocketDebuggerUrl);
  return new Page(ws, browser.port);
}

/// A file URL for a path, the way shots.js writes it. On Windows the drive
/// letter keeps its colon: encoding it makes Chrome refuse the URL.
function fileUrl(file) {
  const parts = path.resolve(file).split(path.sep).map((part, index) =>
    index === 0 && /^[a-zA-Z]:$/.test(part) ? part : encodeURIComponent(part));
  const drive = /^[a-zA-Z]:$/.test(parts[0]);
  return "file://" + (drive ? "/" : "") + parts.join("/");
}

module.exports = { findChrome, launch, openPage, fileUrl };
