// Only included in a temporary playtest. The exported game stays offline.
const trigger = document.createElement("button");
trigger.id = "nova-feedback";
trigger.type = "button";
trigger.setAttribute("aria-label", labels.feedback);
trigger.title = labels.feedback;
trigger.hidden = true;
trigger.innerHTML = '<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M8 18H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2h-6l-5 4zM8 9h8m-8 4h5"/></svg>';
// A landscape game opened by a portrait phone has a large empty margin.
// Keep the hint outside the playing field and remove it on rotation.
if (!labels.portrait) {
  const banner = document.createElement("div");
  banner.id = "nova-landscape";
  const name = document.createElement("strong");
  name.textContent = labels.title;
  const turn = document.createElement("span");
  turn.textContent = labels.rotate;
  banner.append(name, turn);
  document.body.append(banner);
}
function placeTrigger() {
  const ratio = labels.portrait ? 9 / 16 : 16 / 9;
  const { width, height } = document.getElementById("play").getBoundingClientRect();
  const side = (width - height * ratio) / 2;
  const top = (height - width / ratio) / 2;
  trigger.classList.toggle("over-game", side < 52 && top < 48);
}
window.addEventListener("resize", placeTrigger);
placeTrigger();
const sheet = document.createElement("dialog");
sheet.id = "nova-note";
sheet.setAttribute("aria-labelledby", "nova-question");
sheet.innerHTML =
  '<div class="edition"></div><h1 id="nova-question"></h1>' +
  '<textarea maxlength="180" rows="4" aria-labelledby="nova-question"></textarea>' +
  '<div class="foot"><output aria-live="polite"></output><span></span></div>' +
  '<div class="actions"><button type="button" id="back"></button><button type="button" id="submit"></button></div>';
document.body.append(trigger, sheet);
const field = sheet.querySelector("textarea");
const send = sheet.querySelector("#submit");
const result = sheet.querySelector("output");
const count = sheet.querySelector("span");
const back = sheet.querySelector("#back");
sheet.querySelector(".edition").textContent = labels.title + "  /  " + labels.edition;
sheet.querySelector("h1").textContent = labels.ask;
field.placeholder = labels.hint;
back.textContent = labels.resume;
send.textContent = labels.submit;
let pause, notified = false, busy = false;
function refresh() {
  count.textContent = field.value.length + " / 180";
  send.disabled = busy || field.value.trim().length === 0;
  field.readOnly = busy;
}
field.oninput = () => { result.textContent = ""; refresh(); };
trigger.onclick = () => {
  if (!pause || sheet.open) return;
  pause(true);
  result.textContent = "";
  refresh();
  sheet.showModal();
  field.focus();
};
back.onclick = () => sheet.close();
sheet.onclose = () => {
  if (sheet.open) return;
  trigger.blur();
  pause(false);
};
function post(path, body) {
  return fetch("./" + path, {
    method: "POST", cache: "no-store", credentials: "omit", redirect: "error",
    referrerPolicy: "no-referrer", headers: {"X-Nova-Playtest": "1"}, body,
  });
}
send.onclick = async () => {
  if (busy || !field.value.trim()) return;
  busy = true;
  refresh();
  try {
    const response = await post("note", field.value.trim());
    if (response.status === 429) {
      result.textContent = labels.full;
      return;
    }
    if (!response.ok) throw Error();
    result.textContent = labels.sent;
    field.value = "";
  } catch {
    result.textContent = labels.failed;
  } finally {
    busy = false;
    refresh();
  }
};
window.NovaPlatform = {
  bind(listener) { pause = listener; },
  painted() {
    if (!notified) {
      notified = true;
      trigger.hidden = false;
      post("ready", "").catch(() => {});
    }
  },
};
