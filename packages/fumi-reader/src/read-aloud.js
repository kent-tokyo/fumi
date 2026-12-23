// @ts-check
// Reading a book aloud: its own narration (EPUB Media Overlays) or speech
// synthesis, sentence by sentence.

import { langAt, voiceFor, speechSentences } from "./speech.js";

/**
 * What reading aloud needs of the reader.
 * @typedef {object} ReadAloudHost
 * @property {any} book the open book, or null
 * @property {boolean} paged whether it has a fixed layout
 * @property {HTMLIFrameElement} iframe the frame that shows a section
 * @property {number} section the shown section
 * @property {number} page the shown page of it
 * @property {() => ({ node: Node, offset: number } | null)} captureAnchor the first character on the page
 * @property {(rect: DOMRect) => number} pageOfRect
 * @property {(page: number) => void} show turns to a page of the section
 * @property {() => number} nextSection the section read after the shown one, or -1
 * @property {(section: number) => Promise<unknown>} render shows a section from its start
 * @property {(section: number) => Promise<any[]>} overlay a section's Media Overlay clips
 * @property {(path: string) => Promise<string | null>} resourceUrl
 * @property {() => string | null} rateAttribute the reader's speech-rate attribute
 * @property {(speaking: boolean) => void} changed reading started or stopped
 */

export class ReadAloud {
  /** @type {ReadAloudHost} */
  #host;
  /** @type {{ stopped: boolean } | null} */
  #speech = null;

  /** @param {ReadAloudHost} host */
  constructor(host) {
    this.#host = host;
  }

  /**
   * Whether read-aloud is available for the open book: reflowable text, with
   * the book's own narration (EPUB Media Overlays) or speech synthesis.
   */
  get canSpeak() {
    if (!this.#host.book || this.#host.paged) return false;
    return typeof speechSynthesis !== "undefined" || this.#host.book.sections.some((/** @type {any} */ s) => s.narrated);
  }

  /** Whether the book has its own narration (EPUB Media Overlays). */
  get narrated() {
    return Boolean(this.#host.book?.sections.some((/** @type {any} */ s) => s.narrated));
  }

  /** Whether the book is being read aloud. */
  get speaking() {
    return Boolean(this.#speech && !this.#speech.stopped);
  }

  /**
   * Reads the book aloud from the top of the current page, sentence by
   * sentence, highlighting each sentence and turning pages (and sections)
   * as it goes. Sections with a Media Overlay play the book's own recorded
   * narration, highlighting each narrated fragment; others use speech
   * synthesis, where words with ruby are spoken by their reading, so names
   * and rare kanji are pronounced as the book intends. Stops at the end of
   * the book, on stop(), or when the reader turns pages by hand.
   */
  async speak() {
    if (!this.canSpeak || this.speaking) return;
    const speech = { stopped: false };
    this.#speech = speech;
    this.#speechEvent();
    let anchor = this.#host.captureAnchor();
    try {
      book: for (;;) {
        const doc = this.#host.iframe.contentDocument;
        if (!doc) break;
        const section = this.#host.section;
        if (this.#host.book.sections[section]?.narrated) {
          if ((await this.#narrate(doc, section, anchor, speech)) === "moved") {
            anchor = this.#host.captureAnchor();
            continue book;
          }
        } else if (typeof speechSynthesis !== "undefined") {
          // Chrome loads its voice list on first request.
          speechSynthesis.getVoices();
          for (const sentence of speechSentences(doc, anchor)) {
            if (speech.stopped) return;
            // Re-laid out (settings changed, or a new section): pick up from here.
            if (this.#host.iframe.contentDocument !== doc || this.#host.section !== section) {
              anchor = this.#host.captureAnchor();
              continue book;
            }
            this.#speechHighlight(doc, sentence.range);
            const r = sentence.range.getClientRects()[0];
            if (r) {
              const page = this.#host.pageOfRect(r);
              if (page !== this.#host.page) this.#host.show(page);
            }
            const book = this.#host.book?.language && this.#host.book.language !== "und" ? this.#host.book.language : "";
            await this.#say(sentence.text, langAt(sentence.range.startContainer, book));
          }
        }
        if (speech.stopped) return;
        const s = this.#host.nextSection();
        if (s < 0) break;
        await this.#host.render(s);
        anchor = null;
      }
    } finally {
      if (this.#speech === speech) {
        speech.stopped = true;
        this.#speech = null;
        this.#host.iframe.contentWindow?.CSS?.highlights?.delete("fumi-speech");
        this.#speechEvent();
      }
    }
  }

  /** Stops reading aloud. */
  stop() {
    if (!this.#speech) return;
    this.#speech.stopped = true;
    this.#audio?.pause();
    if (typeof speechSynthesis !== "undefined") speechSynthesis.cancel();
  }

  /** Plays narration. @type {HTMLAudioElement | null} */
  #audio = null;

  /**
   * Plays the Media Overlay of the shown section from `anchor`, highlighting
   * each narrated element and turning pages to it. Returns "moved" when the
   * section was re-laid out or changed meanwhile.
   * @param {Document} doc @param {number} section
   * @param {{ node: Node } | null} anchor @param {{ stopped: boolean }} speech
   */
  async #narrate(doc, section, anchor, speech) {
    /** Times in milliseconds. @type {{ text: string, audio: string, begin: number, end: number | null }[]} */
    const clips = await this.#host.overlay(section);
    const path = this.#host.book.sections[section].path;
    const items = clips
      .map((c) => {
        const hash = c.text.indexOf("#");
        let id = hash >= 0 ? c.text.slice(hash + 1) : "";
        try {
          id = decodeURIComponent(id);
        } catch {
          // Keep it as written.
        }
        const el = hash >= 0 && c.text.slice(0, hash) === path && id ? doc.getElementById(id) : null;
        return { ...c, el };
      })
      .filter((c) => c.el);
    let i = 0;
    if (anchor) {
      // The first fragment at or after the top of the page.
      i = items.findIndex((c) => {
        const el = /** @type {Element} */ (c.el);
        return el.contains(anchor.node) || Boolean(anchor.node.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_FOLLOWING);
      });
      if (i < 0) i = items.length;
    }
    const audio = (this.#audio ??= new Audio());
    try {
      for (; i < items.length; i++) {
        if (speech.stopped) return "stopped";
        if (this.#host.iframe.contentDocument !== doc || this.#host.section !== section) return "moved";
        const c = items[i];
        const el = /** @type {Element} */ (c.el);
        const range = doc.createRange();
        range.selectNodeContents(el);
        this.#speechHighlight(doc, range);
        const r = el.getClientRects()[0];
        if (r) {
          const page = this.#host.pageOfRect(r);
          if (page !== this.#host.page) this.#host.show(page);
        }
        await this.#playClip(audio, c, speech);
      }
    } finally {
      audio.pause();
    }
    return "done";
  }

  /**
   * Plays one clip; resolves at its end, or when stopped. Clips that follow
   * on in the same file play on without a seek.
   * @param {HTMLAudioElement} audio
   * @param {{ audio: string, begin: number, end: number | null }} clip
   * @param {{ stopped: boolean }} speech
   */
  async #playClip(audio, clip, speech) {
    const url = await this.#host.resourceUrl(clip.audio);
    if (!url || speech.stopped) return;
    if (audio.src !== url) audio.src = url;
    const rate = parseFloat(this.#host.rateAttribute() || "1");
    audio.playbackRate = Number.isFinite(rate) ? Math.min(4, Math.max(0.3, rate)) : 1;
    const begin = clip.begin / 1000;
    const end = clip.end === null ? null : clip.end / 1000;
    if (audio.paused || Math.abs(audio.currentTime - begin) > 0.3) audio.currentTime = begin;
    // Playback refused (no user gesture, say): stop rather than race on.
    if (audio.paused && !(await audio.play().then(() => true, () => false))) speech.stopped = true;
    await new Promise((resolve) => {
      const done = () => speech.stopped || audio.ended || audio.error || audio.paused || (end !== null && audio.currentTime >= end - 0.02);
      const timer = setInterval(() => {
        if (!done()) return;
        clearInterval(timer);
        resolve(undefined);
      }, 25);
    });
  }

  #speechEvent() {
    this.#host.changed(this.speaking);
  }

  /** @param {Document} doc @param {Range} range */
  #speechHighlight(doc, range) {
    const win = /** @type {any} */ (doc.defaultView);
    if (win?.CSS?.highlights && win.Highlight) win.CSS.highlights.set("fumi-speech", new win.Highlight(range));
  }

  /**
   * Speaks one sentence in `lang` (BCP 47), with the voice that best fits
   * it; resolves when it ends or is cancelled.
   * @param {string} text @param {string} lang
   */
  #say(text, lang) {
    return new Promise((resolve) => {
      const u = new SpeechSynthesisUtterance(text);
      if (lang) {
        u.lang = lang;
        const voice = voiceFor(speechSynthesis.getVoices(), lang);
        if (voice) u.voice = /** @type {SpeechSynthesisVoice} */ (voice);
      }
      const rate = parseFloat(this.#host.rateAttribute() || "1");
      u.rate = Number.isFinite(rate) ? Math.min(4, Math.max(0.3, rate)) : 1;
      u.onend = () => resolve(undefined);
      u.onerror = () => resolve(undefined);
      speechSynthesis.speak(u);
    });
  }
}
