const raw = document.querySelector("#raw");
const cleaned = document.querySelector("output");
const next = document.querySelector("button");
const samples = [
  [raw.textContent, cleaned.textContent],
  [
    "can you can you move lunch to Friday not Thursday",
    "Can you move lunch to Friday, not Thursday?",
  ],
  [
    "I uh I haven’t sent the photos to Maya yet",
    "I haven’t sent the photos to Maya yet.",
  ],
];
let index = 0;
next.hidden = false;
next.addEventListener("click", () => {
  index = (index + 1) % samples.length;
  [raw.textContent, cleaned.textContent] = samples[index];
  document.querySelector("#counter").textContent =
    `Example ${index + 1} of ${samples.length}`;
});
