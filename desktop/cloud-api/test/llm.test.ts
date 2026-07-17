// Unit tests for LLM helper — extraction prompt, JSON parsing, entity type mapping.
import { describe, expect, it } from "bun:test";
import {
  EXTRACTION_PROMPT,
  mapEntityType,
  buildExtractionPrompt,
  parseExtractionResponse,
} from "../src/lib/llm";

describe("EXTRACTION_PROMPT", () => {
  it("contains the entity type enumeration from extract.rs", () => {
    expect(EXTRACTION_PROMPT).toContain("agent|concept|technology|project|document|memory|feature|email|task|conversation");
  });

  it("contains the relationship label enumeration from extract.rs", () => {
    expect(EXTRACTION_PROMPT).toContain("works_at|knows|uses|built_with|part_of|member_of|speaks|prefers|related_to|created|manages");
  });

  it("contains the max entity/relationship limits", () => {
    expect(EXTRACTION_PROMPT).toContain("maximum 8 entities and 12 relationships");
  });
});

describe("mapEntityType", () => {
  it("maps person/agent/user to agent", () => {
    expect(mapEntityType("person")).toBe("agent");
    expect(mapEntityType("agent")).toBe("agent");
    expect(mapEntityType("user")).toBe("agent");
  });

  it("maps organization/company/concept to concept", () => {
    expect(mapEntityType("organization")).toBe("concept");
    expect(mapEntityType("company")).toBe("concept");
    expect(mapEntityType("concept")).toBe("concept");
    expect(mapEntityType("place")).toBe("concept");
    expect(mapEntityType("location")).toBe("concept");
  });

  it("maps technology/tech/tool/framework to technology", () => {
    expect(mapEntityType("technology")).toBe("technology");
    expect(mapEntityType("tech")).toBe("technology");
    expect(mapEntityType("tool")).toBe("technology");
    expect(mapEntityType("framework")).toBe("technology");
  });

  it("maps document/file/thing to document", () => {
    expect(mapEntityType("document")).toBe("document");
    expect(mapEntityType("file")).toBe("document");
    expect(mapEntityType("thing")).toBe("document");
  });

  it("maps project to project", () => {
    expect(mapEntityType("project")).toBe("project");
  });

  it("defaults unknown types to concept", () => {
    expect(mapEntityType("unknown-type")).toBe("concept");
    expect(mapEntityType("")).toBe("concept");
  });

  it("is case-insensitive", () => {
    expect(mapEntityType("PERSON")).toBe("agent");
    expect(mapEntityType("Organization")).toBe("concept");
  });
});

describe("buildExtractionPrompt", () => {
  it("includes the extraction prompt, existing context, and conversation", () => {
    const prompt = buildExtractionPrompt("User: hello\nAssistant: hi", ["Acme Corp", "Jane"]);
    expect(prompt).toContain(EXTRACTION_PROMPT);
    expect(prompt).toContain("Existing entities in the graph: Acme Corp, Jane");
    expect(prompt).toContain("User: hello\nAssistant: hi");
  });

  it("shows 'No existing entities' when the list is empty", () => {
    const prompt = buildExtractionPrompt("hello world", []);
    expect(prompt).toContain("No existing entities.");
  });

  it("truncates conversation text to 4000 chars", () => {
    const longText = "a".repeat(5000);
    const prompt = buildExtractionPrompt(longText, []);
    expect(prompt.length).toBeLessThan(longText.length + EXTRACTION_PROMPT.length + 100);
  });
});

describe("parseExtractionResponse", () => {
  it("parses plain JSON with entities and relationships", () => {
    const json = JSON.stringify({
      entities: [{ label: "Acme Corp", entity_type: "organization", aliases: ["Acme"] }],
      relationships: [{ source: "Acme Corp", target: "John", label: "employs" }],
    });
    const result = parseExtractionResponse(json);
    expect(result).not.toBeNull();
    expect(result!.entities.length).toBe(1);
    expect(result!.entities[0].label).toBe("Acme Corp");
    expect(result!.relationships.length).toBe(1);
  });

  it("parses markdown-wrapped JSON", () => {
    const content = 'Here are the entities:\n```json\n{"entities":[{"label":"Jane","entity_type":"person","aliases":[]}],"relationships":[]}\n```\nDone.';
    const result = parseExtractionResponse(content);
    expect(result).not.toBeNull();
    expect(result!.entities.length).toBe(1);
    expect(result!.entities[0].label).toBe("Jane");
  });

  it("parses JSON embedded in prose (first { to last })", () => {
    const content = 'Sure! {"entities":[{"label":"Bob","entity_type":"person","aliases":[]}],"relationships":[]} Hope that helps!';
    const result = parseExtractionResponse(content);
    expect(result).not.toBeNull();
    expect(result!.entities[0].label).toBe("Bob");
  });

  it("returns null for empty extraction", () => {
    expect(parseExtractionResponse('{"entities":[],"relationships":[]}')).toBeNull();
  });

  it("returns null for invalid JSON", () => {
    expect(parseExtractionResponse("not json at all")).toBeNull();
    expect(parseExtractionResponse("")).toBeNull();
  });
});
