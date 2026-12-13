// localStorage bridge for Lineage Below (miniquad plugin). Load after gl.js.
miniquad_add_plugin({
    name: "lb_storage",
    version: 1,
    register_plugin: function (importObject) {
        var pending = null;
        var dec = new TextDecoder();
        var enc = new TextEncoder();
        function str(ptr, len) {
            return dec.decode(new Uint8Array(wasm_memory.buffer, ptr, len));
        }
        importObject.env.lb_store_set = function (kp, kl, vp, vl) {
            try { window.localStorage.setItem(str(kp, kl), str(vp, vl)); } catch (e) { console.warn("save failed", e); }
        };
        importObject.env.lb_store_len = function (kp, kl) {
            var v = null;
            try { v = window.localStorage.getItem(str(kp, kl)); } catch (e) { }
            if (v === null) { pending = null; return -1; }
            pending = enc.encode(v);
            return pending.length;
        };
        importObject.env.lb_store_get = function (kp, kl, buf) {
            if (pending) { new Uint8Array(wasm_memory.buffer, buf, pending.length).set(pending); pending = null; }
        };
        // a native text prompt: the simplest way to get a phone's keyboard up over a canvas
        importObject.env.lb_prompt = function (tp, tl, vp, vl) {
            var r = null;
            try { r = window.prompt(str(tp, tl), str(vp, vl)); } catch (e) { }
            if (r === null) { pending = null; return -1; }
            pending = enc.encode(r);
            return pending.length;
        };
        importObject.env.lb_store_remove = function (kp, kl) {
            try { window.localStorage.removeItem(str(kp, kl)); } catch (e) { }
        };
    }
});
