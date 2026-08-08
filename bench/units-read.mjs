/**
 * Minimal reader for the units.toml that build-units.mjs generates.
 *
 * Deliberately not a general TOML parser: this file has one shape, it is
 * machine-written, and a dependency here would be a dependency in the hot path
 * of every sweep. If the generator's output shape changes, this must too — they
 * are one format with two ends.
 */
import { readFileSync } from "node:fs";

const scalar = (v) => {
  v = v.trim();
  if (v === "true") return true;
  if (v === "false") return false;
  if (/^-?\d+$/.test(v)) return Number(v);
  if (v.startsWith('"')) return JSON.parse(v);
  return v;
};

export function readUnits(path) {
  const lines = readFileSync(path, "utf8").split("\n");
  const units = [];
  let cur = null;
  let arrayKey = null;
  let arrayBuf = [];

  for (const raw of lines) {
    const line = raw.trim();
    if (arrayKey) {
      if (line === "]") {
        cur[arrayKey] = arrayBuf;
        arrayKey = null;
        arrayBuf = [];
      } else if (line) {
        arrayBuf.push(scalar(line.replace(/,$/, "")));
      }
      continue;
    }
    if (line === "[[unit]]") {
      cur = {};
      units.push(cur);
      continue;
    }
    if (!cur || !line || line.startsWith("#")) continue;
    const eq = line.indexOf("=");
    if (eq < 0) continue;
    const key = line.slice(0, eq).trim();
    const val = line.slice(eq + 1).trim();
    if (val === "[") {
      arrayKey = key;
      arrayBuf = [];
    } else if (val.startsWith("[") && val.endsWith("]")) {
      cur[key] = val.slice(1, -1).split(",").map(scalar).filter((s) => s !== "");
    } else {
      cur[key] = scalar(val);
    }
  }
  return units;
}
