# mcp/ — IR → sql-mcp emit 어댑터

Hub IR 문서를 **sql-mcp 등록 JSON**으로 내보내 NL2SQL/`sql-mcp` MCP 도구가 **단일 스키마**로 조회하게 한다. 컴포넌트 간 계약은 [ARCHITECTURE.md](../ARCHITECTURE.md) §5·§5.1.

## 범위

- 입력: Universal Semantic IR 문서 JSON (`table` / `view` / `cube` / `metric` / `segment`, …)
- 출력: sql-mcp `document.schema.json`과 호환되도록 IR-only 필드를 **strip**한 동일 kind 문서
- Strip (ARCHITECTURE §5.1 + 스키마 갭):
  - `cube.role_playing` (및 동명 키)
  - `viewJoin.snowflake_path`
  - 멤버 `unresolved` (`dimension` / `fact` / `metric`)
- **유지:** `cube.hierarchies` (sql-mcp adopt)
- Non-goals: sql-mcp 서버·MCP 툴 구현, role_playing→dimension/join 전개, dbt/Cube/`slg` 재작업, IR 스키마 필드 추가

조회 경로: emit JSON → sql-mcp `POST /api/meta` 등록 → MCP `list_tables` / `describe_table` 등. 이 크레이트는 **emit만** 담당하며 런타임에 sql-mcp 패키지를 참조하지 않는다.

## Commands

```bash
# 워크스페이스 루트
cargo test -p uni_semantic_mcp
```
