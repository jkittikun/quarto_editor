import { describe, it, expect } from "vitest";
import { formatNames, isRevealFormat, inheritedFormats, isRevealDoc, nearestSubProject, type SubProject } from "../src/core/project";
import { buildIndex } from "../src/core/xref";

describe("Reveal.js detection", () => {
  it("reads format names in every shape", () => {
    expect(formatNames("revealjs")).toEqual(["revealjs"]);
    expect(formatNames({ revealjs: { theme: "dark" }, html: "default" })).toEqual(["revealjs", "html"]);
    expect(formatNames(["html", "pdf"])).toEqual(["html", "pdf"]);
    expect(formatNames(undefined)).toEqual([]);
  });

  it("knows formats from extensions built on revealjs", () => {
    expect(isRevealFormat("revealjs")).toBe(true);
    expect(isRevealFormat("kj-revealjs")).toBe(true);
    expect(isRevealFormat("html")).toBe(false);
    expect(isRevealFormat("revealjs-ish-html")).toBe(true); // starts with revealjs, as before
  });

  it("inherits from the nearest folder metadata, then the project", () => {
    const dirs = new Map([["week3", ["revealjs"]], ["", ["html"]]]);
    expect(inheritedFormats("week3/slides.qmd", dirs, ["html"])).toEqual(["revealjs"]);
    expect(inheritedFormats("week3/extra/more.qmd", dirs, ["html"])).toEqual(["revealjs"]);
    expect(inheritedFormats("ch1.qmd", dirs, ["pdf"])).toEqual(["html"]);
    expect(inheritedFormats("week30/x.qmd", new Map([["week3", ["revealjs"]]]), ["html"])).toEqual(["html"]);
  });

  it("a nested project (its own _quarto.yml) sets the format of its files", () => {
    // course-251419/_quarto.yml is a book (html); slides_v2/_quarto.yml is type: default, format: revealjs
    const subs = new Map<string, SubProject>([["slides_v2", { formats: ["revealjs"], outputDir: "_site" }]]);
    expect(inheritedFormats("slides_v2/03-image-processing.qmd", new Map(), ["html"], subs)).toEqual(["revealjs"]);
    expect(inheritedFormats("slides_v2/extra/a.qmd", new Map(), ["html"], subs)).toEqual(["revealjs"]);
    expect(inheritedFormats("ch1.qmd", new Map(), ["html"], subs)).toEqual(["html"]);
    // the book's _metadata.yml above the nested project doesn't reach into it
    expect(inheritedFormats("slides_v2/03.qmd", new Map([["", ["pdf"]]]), ["html"], subs)).toEqual(["revealjs"]);
    // a nested project with no format: nothing from the book applies either
    const bare = new Map<string, SubProject>([["notes", { formats: [], outputDir: null }]]);
    expect(inheritedFormats("notes/a.qmd", new Map(), ["revealjs"], bare)).toEqual([]);
    expect(nearestSubProject("slides_v2/03.html", subs)).toBe("slides_v2");
    expect(nearestSubProject("slides/lec1.html", subs)).toBeNull();
    const deck = '---\ntitle: "การประมวลผลภาพ"\nfooter: "251419"\n---\n\n## วิธีเรียน\n';
    expect(isRevealDoc(deck, inheritedFormats("slides_v2/03-image-processing.qmd", new Map(), ["html"], subs))).toBe(true);
  });

  it("front matter wins; without a format the inherited formats decide", () => {
    const deck = '---\ntitle: "การประมวลผลภาพ"\nauthor: KJ\nfooter: "251419"\n---\n\n## วิธีเรียน\n';
    expect(isRevealDoc(deck, ["revealjs"])).toBe(true); // _metadata.yml says revealjs
    expect(isRevealDoc(deck, ["html"])).toBe(false);
    expect(isRevealDoc("---\nformat: html\n---\n", ["revealjs"])).toBe(false);
    expect(isRevealDoc("---\nformat: kj-revealjs\n---\n", [])).toBe(true);
  });

  it("reads front matter longer than 4000 characters, and after a BOM", () => {
    const long = "---\ntitle-slide-attributes:\n  data-note: " + "ก".repeat(5000) + "\nformat: revealjs\n---\n\n## A\n";
    expect(isRevealDoc(long, [])).toBe(true);
    expect(isRevealDoc("\uFEFF---\nformat: revealjs\n---\n", [])).toBe(true);
  });
});

describe("numbering in a book", () => {
  it("doesn't number files outside the chapters", () => {
    const idx = buildIndex(
      [
        { file: "index.qmd", src: "# Preface\n" },
        { file: "ch1.qmd", src: "# One\n\n## Sec {#sec-a}\n" },
        { file: "slides/w3.qmd", src: "---\ntitle: Deck\n---\n\n## วิธีเรียน {#sec-how}\n", outsideBook: true },
      ],
      true,
    );
    expect(idx.chapters.get("ch1.qmd")?.number).toBe("2");
    expect(idx.chapters.get("slides/w3.qmd")?.number).toBeNull();
    expect(idx.targets.get("sec-how")?.number ?? null).not.toMatch(/^\d+\./);
  });
});
