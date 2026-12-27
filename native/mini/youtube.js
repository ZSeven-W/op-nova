// The editor can also preview an extracted build with the SDK offline.
(function (sdk) {
  if (!sdk || !sdk.game || !sdk.system) return;
  let ready = false;
  const mute = (enabled) => {
    // Nova's current canvas runtime is silent. Keep media muted if a host
    // supplies a video, and never start playback on a sound preference change.
    for (const media of document.querySelectorAll("audio, video")) media.muted = !enabled;
  };
  window.NovaPlatform = {
    bind(pause) {
      sdk.system.onPause(() => pause(true));
      sdk.system.onResume(() => pause(false));
      mute(sdk.system.isAudioEnabled());
      sdk.system.onAudioEnabledChange(mute);
    },
    painted() {
      if (ready) return;
      ready = true;
      sdk.game.firstFrameReady();
      sdk.game.gameReady();
    },
  };
})(window.ytgame);
