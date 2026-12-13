// Lineage Below audio output: pulls samples synthesised in Rust (lb_audio_fill) into WebAudio.
// Browsers only allow sound after a user gesture, so the context starts on the first tap/key.
(function () {
    var ctx = null, node = null;
    function start() {
        if (ctx) { if (ctx.state === "suspended") ctx.resume(); return; }
        if (typeof wasm_exports === "undefined" || !wasm_exports || !wasm_exports.lb_audio_fill) return;
        var AC = window.AudioContext || window.webkitAudioContext;
        if (!AC) return;
        try { ctx = new AC({ sampleRate: 22050 }); } catch (e) { ctx = new AC(); }
        node = ctx.createScriptProcessor(1024, 0, 1);
        node.onaudioprocess = function (ev) {
            var out = ev.outputBuffer.getChannelData(0);
            var ptr = wasm_exports.lb_audio_fill(out.length, ctx.sampleRate);
            out.set(new Float32Array(wasm_memory.buffer, ptr, out.length));
        };
        node.connect(ctx.destination);
        if (ctx.state === "suspended") ctx.resume();
    }
    ["pointerdown", "touchend", "keydown", "mousedown"].forEach(function (ev) {
        window.addEventListener(ev, start, { capture: true, passive: true });
    });
    // save battery: stop the audio thread while the tab is hidden
    document.addEventListener("visibilitychange", function () {
        if (!ctx) return;
        if (document.hidden) ctx.suspend(); else ctx.resume();
    });
    miniquad_add_plugin({ name: "lb_audio", version: 1 });
})();
