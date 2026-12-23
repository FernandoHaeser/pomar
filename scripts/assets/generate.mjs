import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import * as logo from "./logo.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..");

function write(relative, content) {
  const target = join(root, relative);
  mkdirSync(dirname(target), { recursive: true });
  writeFileSync(target, content);
}

write("branding/logo/symbol.svg", logo.symbolSvg("light"));
write("branding/logo/symbol-dark.svg", logo.symbolSvg("dark"));
write("branding/logo/symbol-mono.svg", logo.monoSvg("#14201A", "monochrome"));
write("branding/logo/symbol-mono-white.svg", logo.monoSvg("#FFFFFF", "monochrome white"));
write("branding/logo/logo-horizontal.svg", logo.horizontalSvg("light"));
write("branding/logo/logo-horizontal-dark.svg", logo.horizontalSvg("dark"));
write("branding/logo/logo-horizontal-mono.svg", logo.horizontalMonoSvg("#14201A"));
write("branding/logo/favicon.svg", logo.faviconSvg());
write("branding/logo/icon-1024.svg", logo.iconSvg());
