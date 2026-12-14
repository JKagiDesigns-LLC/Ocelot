// Ocelot website behaviour: scroll reveals and the demo carousel.
// Everything degrades gracefully — without JS the page still reads top to
// bottom, the carousel just shows its first slide.

(() => {
  "use strict";

  // Mark the document as scripted so the reveal CSS (which hides content
  // until it scrolls into view) only applies when something can unhide it.
  document.documentElement.classList.add("js");

  // --- reveal on scroll -----------------------------------------------------
  // Cards, sections and carousel copies fade up once as they enter the
  // viewport; the observer unobserves itself per element so it fires once.
  const revealables = document.querySelectorAll(
    ".section, .card, .carousel, .mp-card",
  );
  if ("IntersectionObserver" in window) {
    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) {
            entry.target.classList.add("revealed");
            observer.unobserve(entry.target);
          }
        }
      },
      { rootMargin: "0px 0px -40px 0px", threshold: 0.05 },
    );
    for (const el of revealables) observer.observe(el);
  } else {
    for (const el of revealables) el.classList.add("revealed");
  }

  // --- demo carousel ---------------------------------------------------------
  // Slides are stacked and cross-faded; autoplay pauses on hover or focus so
  // the animated demos can be watched at leisure, and the dots keep position.
  const carousel = document.getElementById("demo-carousel");
  if (!carousel) return;
  const slides = Array.from(carousel.querySelectorAll(".carousel-slide"));
  const dotsBox = carousel.querySelector(".carousel-dots");
  if (slides.length === 0 || !dotsBox) return;

  let index = 0;
  let timer = null;
  const AUTOPLAY_MS = 6000;

  const dots = slides.map((_, i) => {
    const dot = document.createElement("button");
    dot.className = "carousel-dot";
    dot.setAttribute("aria-label", `Go to slide ${i + 1}`);
    dot.addEventListener("click", () => show(i));
    dotsBox.appendChild(dot);
    return dot;
  });

  function show(next) {
    index = (next + slides.length) % slides.length;
    slides.forEach((slide, i) => {
      slide.classList.toggle("active", i === index);
      // Restart each slide's CSS animations when it becomes visible again.
      if (i === index) {
        for (const el of slide.querySelectorAll(".type, .pop")) {
          el.style.animation = "none";
          // Force reflow so the animation restarts from the beginning.
          void el.offsetWidth;
          el.style.animation = "";
        }
      }
    });
    dots.forEach((dot, i) => dot.classList.toggle("active", i === index));
  }

  function autoplay() {
    stop();
    timer = window.setInterval(() => show(index + 1), AUTOPLAY_MS);
  }
  function stop() {
    if (timer !== null) {
      window.clearInterval(timer);
      timer = null;
    }
  }

  for (const btn of carousel.querySelectorAll(".carousel-btn")) {
    btn.addEventListener("click", () => {
      show(index + Number(btn.dataset.dir || 1));
      autoplay();
    });
  }
  carousel.addEventListener("mouseenter", stop);
  carousel.addEventListener("mouseleave", autoplay);
  carousel.addEventListener("focusin", stop);
  carousel.addEventListener("focusout", autoplay);

  // Keyboard: left and right arrows move slides when the carousel is focused.
  carousel.setAttribute("tabindex", "0");
  carousel.addEventListener("keydown", (event) => {
    if (event.key === "ArrowLeft") {
      show(index - 1);
      autoplay();
    } else if (event.key === "ArrowRight") {
      show(index + 1);
      autoplay();
    }
  });

  show(0);
  autoplay();
})();