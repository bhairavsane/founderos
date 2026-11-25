# Competitor Benchmark Operator Guides (Human-Required)

This guide provides standardized, step-by-step procedures for human operators to evaluate competitor tools on reference hardware. Do not install or automate competitor tools from within automated harnesses.

---

## 1. Test Systems and Tools
- **macOS Spotlight**: macOS Sequoia (15.x), built-in Spotlight indexer.
- **Raycast**: Raycast for Mac (Core/Pro), local file search extension.
- **Windows Search / Semantic Search**: Windows 11 (23H2/24H2), Enhanced Search indexing enabled.
- **Microsoft Copilot**: Windows Copilot / Microsoft 365 Copilot with local file integration.

---

## 2. Standardized Operator Checklist

### Step 1: Corpus Setup
1. Copy the synthetic benchmark corpus (50 files: 20 text, 20 images, 5 audio recordings, 5 videos) into a dedicated folder `~/BenchmarkCorpus`.
2. Allow indexing to complete (verify indexer status in OS settings).

### Step 2: Query Evaluation Procedure
Run each of the 10 standardized benchmark queries:
1. `Founding Cap Table Convertible` (Target: `doc_01.txt`)
2. `SOC2 Offline Privacy Compliance` (Target: `doc_02.txt`)
3. `Product Launch Roadmap Beta` (Target: `doc_03.txt`)
4. `Deep Tech AI Vector Search Engine` (Target: `doc_04.txt`)
5. `Blue navigation sidebar dashboard` (Target: `img_01.png`)
6. `architecture flowchart showing SQLite` (Target: `img_02.png`)
7. `Financial growth quarterly revenue chart` (Target: `img_03.png`)
8. `Xerophylla pricing` (Target: `meeting_03.wav` @ 440s)
9. `Action items finalized next week` (Target: `meeting_03.wav` @ 550s)
10. `Keyframe scene change analytics dashboard` (Target: `demo_01.mp4` @ 120s)

### Step 3: Record Measurements
For each query, record:
- **Top Result**: Filename of first result.
- **Rank of Target**: Rank position (1 = first, None if absent in top 10).
- **Perceived Latency**: Cold summon latency (ms) and keystroke-to-result latency (ms).
- **Multimodal Support**: Whether audio timestamp or video scene keyframe was identified.
- **Offline Functionality**: Whether search works with Wi-Fi / Ethernet disabled.

---

## 3. Data Entry
Input your recorded values into `docs/benchmarks/competitor_data_template.json` under the respective tool section.
