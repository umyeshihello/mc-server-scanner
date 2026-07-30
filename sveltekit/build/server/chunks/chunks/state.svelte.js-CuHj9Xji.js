import { n as noop } from './index.js-Cy2wv3pY.js';
import './exports.js-8HOoaa4e.js';
import './utils.js-C_uV9PPW.js';
import './root.js-C2f0vk1U.js';

const is_legacy = noop.toString().includes("$$") || /function \w+\(\) \{\}/.test(noop.toString());
const placeholder_url = "a:";
if (is_legacy) {
  ({
    url: new URL(placeholder_url)
  });
}
//# sourceMappingURL=state.svelte.js-CuHj9Xji.js.map
