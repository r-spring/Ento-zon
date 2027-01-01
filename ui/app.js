(() => {
  "use strict";

  const bridge = window.entomaticaAddon || null;

  const statusDot = document.getElementById("status-dot");
  const coveragePill = document.getElementById("coverage-pill");
  const retentionLabel = document.getElementById("retention-label");
  const btnRefresh = document.getElementById("btn-refresh");
  const btnPurge = document.getElementById("btn-purge");
  const btnPurgeConfirm = document.getElementById("btn-purge-confirm");

  const coverageBody = document.getElementById("coverage-body");
  const coverageEmpty = document.getElementById("coverage-empty");
  const sensitivityPanel = document.getElementById("sensitivity-panel");
  const driftList = document.getElementById("drift-list");
  const driftEmpty = document.getElementById("drift-empty");
  const cohortBody = document.getElementById("cohort-body");
  const cohortEmpty = document.getElementById("cohort-empty");
  const auditBody = document.getElementById("audit-body");
  const auditEmpty = document.getElementById("audit-empty");

  const verdictTaskId = document.getElementById("verdict-task-id");
  const verdictTag = document.getElementById("verdict-tag");
  const verdictConfirm = document.getElementById("verdict-confirm");
  const verdictStatus = document.getElementById("verdict-status");

  const boardSelect = document.getElementById("board-select");
  const phaseLabel = document.getElementById("phase");
  const recentList = document.getElementById("recent-list");
  const recentEmpty = document.getElementById("recent-empty");
  const auditCard = document.getElementById("audit-card");

  let boardId = "default";
  let boardsKey = "";

  function clear(node) {
    while (node.firstChild) {
      node.removeChild(node.firstChild);
    }
  }

  function el(tag, className, text) {
    const node = document.createElement(tag);
    if (className) {
      node.className = className;
    }
    if (text !== undefined && text !== null) {
      node.textContent = String(text);
    }
    return node;
  }

  function fmtPctFromBps(bps) {
    if (typeof bps !== "number" || !Number.isFinite(bps)) {
      return "unknown";
    }
    return (bps / 100).toFixed(1) + "%";
  }

  function fmtNum(value) {
    if (typeof value !== "number" || !Number.isFinite(value)) {
      return "unknown";
    }
    return value.toLocaleString();
  }

  function toneClass(status) {
    if (status === "pass" || status === "ok" || status === "complete") {
      return "ok";
    }
    if (status === "hold" || status === "warn" || status === "partial") {
      return "warn";
    }
    if (status === "halt" || status === "err" || status === "error" || status === "rejected") {
      return "err";
    }
    return "";
  }

  function emit(eventName, payload) {
    if (bridge && typeof bridge.emit === "function") {
      bridge.emit(eventName, payload);
      return true;
    }
    return false;
  }

  function renderHeader(msg) {
    retentionLabel.textContent = "Retention: " + (msg.retention || "unknown");
    const head = msg.headline || {};
    const tone = toneClass(head.tone);
    statusDot.className = "dot " + tone;
    coveragePill.className = "pill " + tone;
    coveragePill.textContent = String(head.text || "unknown").replace("Ento-zon · ", "");
    coveragePill.title = head.tooltip || "";

    boardId = msg.board_id || "default";
    const boards = Array.isArray(msg.boards) ? msg.boards : [];
    boardSelect.classList.toggle("hidden", boards.length < 2);
    // Rebuilding an open list would close it, so only do that when the projects change.
    const key = JSON.stringify(boards);
    if (key !== boardsKey) {
      boardsKey = key;
      clear(boardSelect);
      for (const board of boards) {
        const option = el("option", "", board.name || board.id);
        option.value = board.id;
        boardSelect.appendChild(option);
      }
    }
    boardSelect.value = boardId;
  }

  function renderRecent(phase, rows) {
    phaseLabel.textContent = phase || "unknown";
    clear(recentList);
    const items = Array.isArray(rows) ? rows : [];
    recentEmpty.classList.toggle("hidden", items.length > 0);
    for (const row of items) {
      const li = el("li");
      li.appendChild(el("time", "", new Date(row.at * 1000).toLocaleTimeString()));
      li.appendChild(el("span", "", row.what));
      recentList.appendChild(li);
    }
  }

  function renderCoverage(rows) {
    clear(coverageBody);
    if (!Array.isArray(rows) || rows.length === 0) {
      coverageEmpty.classList.remove("hidden");
      return;
    }
    coverageEmpty.classList.add("hidden");

    for (const row of rows) {
      const tr = document.createElement("tr");
      tr.appendChild(el("td", "", row.provider || "unknown"));
      tr.appendChild(el("td", "", row.model || "unknown"));
      tr.appendChild(el("td", "", row.effort || "unknown"));
      tr.appendChild(el("td", "num", fmtNum(row.calls)));
      tr.appendChild(el("td", "num", fmtPctFromBps(row.metered_bps)));
      tr.appendChild(el("td", "num", fmtPctFromBps(row.served_bps)));
      tr.appendChild(el("td", "num", fmtPctFromBps(row.verdict_bps)));
      const badgeCell = document.createElement("td");
      const status = row.status || "unknown";
      badgeCell.appendChild(el("span", "pill " + toneClass(status), status));
      tr.appendChild(badgeCell);
      coverageBody.appendChild(tr);
    }
  }

  function renderSensitivity(bounds) {
    clear(sensitivityPanel);
    if (!Array.isArray(bounds) || bounds.length === 0) {
      sensitivityPanel.appendChild(el("p", "empty", "No tasks yet."));
      return;
    }

    for (const item of bounds) {
      const row = el("div", "bound-row");
      const lo = Math.max(0, Math.min(10000, Number(item.lower_bps || 0)));
      const hi = Math.max(lo, Math.min(10000, Number(item.upper_bps || 0)));

      const head = el("div", "bound-head");
      head.appendChild(el("span", "", item.label || "metric"));
      head.appendChild(el("span", "", fmtPctFromBps(lo) + " – " + fmtPctFromBps(hi)));

      const track = el("div", "bound-track");
      const fill = el("div", "bound-fill");
      fill.style.left = (lo / 100).toFixed(1) + "%";
      fill.style.width = Math.max(1, (hi - lo) / 100).toFixed(1) + "%";
      track.appendChild(fill);

      row.appendChild(head);
      row.appendChild(track);
      sensitivityPanel.appendChild(row);
    }
  }

  function renderDrift(flags) {
    clear(driftList);
    if (!Array.isArray(flags) || flags.length === 0) {
      driftEmpty.classList.remove("hidden");
      return;
    }
    driftEmpty.classList.add("hidden");

    for (const flag of flags) {
      const severity = flag.severity === "halt" ? "err" : "warn";
      const text = (flag.code || "drift") + ": " + (flag.detail || flag.reason || "flagged");
      driftList.appendChild(el("li", "flag-item " + severity, text));
    }
  }

  function renderCohorts(rows) {
    clear(cohortBody);
    if (!Array.isArray(rows) || rows.length === 0) {
      cohortEmpty.classList.remove("hidden");
      return;
    }
    cohortEmpty.classList.add("hidden");

    for (const row of rows) {
      const tr = document.createElement("tr");
      tr.appendChild(el("td", "", row.cohort || "unknown"));
      tr.appendChild(el("td", "num", fmtNum(row.sample_count)));
      tr.appendChild(el("td", "num", fmtNum(row.graded)));
      tr.appendChild(el("td", "num", fmtNum(row.accepted)));
      tr.appendChild(el("td", "num", fmtNum(row.fresh_tokens)));
      tr.appendChild(el("td", "num", fmtNum(row.cost_per_accepted_goal)));
      const statusCell = document.createElement("td");
      const status = row.eligibility || "hold";
      statusCell.appendChild(el("span", "pill " + toneClass(status), status === "ok" ? "yes" : "not yet"));
      tr.appendChild(statusCell);
      cohortBody.appendChild(tr);
    }
  }

  function renderAudit(rows) {
    clear(auditBody);
    auditCard.classList.toggle("hidden", !Array.isArray(rows) || rows.length === 0);
    if (!Array.isArray(rows) || rows.length === 0) {
      auditEmpty.classList.remove("hidden");
      return;
    }
    auditEmpty.classList.add("hidden");

    for (const row of rows) {
      const tr = document.createElement("tr");
      tr.appendChild(el("td", "", row.at || "—"));
      tr.appendChild(el("td", "", row.decision || "—"));
      tr.appendChild(el("td", "", row.recommended || "none"));
      tr.appendChild(el("td", "", row.selected || "—"));
      tr.appendChild(el("td", "", row.verdict || "unreviewed"));
      auditBody.appendChild(tr);
    }
  }

  function renderMessage(msg) {
    if (!msg || typeof msg !== "object") {
      return;
    }
    if (msg.type === "started") {
      emit("refresh", { board_id: boardId });
      return;
    }
    if (msg.type === "purged") {
      verdictStatus.textContent =
        "Ento-zon's saved copy is deleted. Entomatica keeps its own records: delete those with entomatica measure delete.";
      return;
    }
    renderHeader(msg);
    renderRecent(msg.phase, msg.recent);
    renderCoverage(msg.coverage_matrix);
    renderSensitivity(msg.sensitivity_bounds);
    renderDrift(msg.drift_flags);
    renderCohorts(msg.cohort_economics);
    renderAudit(msg.audit_log);
  }

  btnRefresh.addEventListener("click", () => {
    btnPurgeConfirm.classList.add("hidden");
    if (!emit("refresh", { board_id: boardId })) {
      verdictStatus.textContent = "Entomatica host bridge is unavailable in standalone preview.";
    }
  });

  boardSelect.addEventListener("change", () => emit("refresh", { board_id: boardSelect.value }));

  btnPurge.addEventListener("click", () => {
    btnPurgeConfirm.classList.remove("hidden");
  });

  btnPurgeConfirm.addEventListener("click", () => {
    btnPurgeConfirm.classList.add("hidden");
    if (emit("purge", { user_confirmed: true })) {
      verdictStatus.textContent = "Purge requested.";
    } else {
      verdictStatus.textContent = "Entomatica host bridge is unavailable in standalone preview.";
    }
  });

  const verdictButtons = document.querySelectorAll("[data-verdict]");
  for (const btn of verdictButtons) {
    btn.addEventListener("click", () => {
      const verdict = btn.getAttribute("data-verdict");
      const taskId = Number.parseInt(verdictTaskId.value, 10);
      if (!Number.isSafeInteger(taskId) || taskId < 1) {
        verdictStatus.textContent = "Enter a valid positive integer Task ID.";
        return;
      }
      if (!verdictConfirm.checked) {
        verdictStatus.textContent = "Check 'Confirm user verdict' before recording.";
        return;
      }
      const tag = verdictTag.value || null;
      const sent = emit("verdict", {
        board_id: boardId,
        task_id: taskId,
        verdict,
        tag,
        user_confirmed: true,
      });
      if (sent) {
        verdictConfirm.checked = false;
        verdictStatus.textContent = "Recorded verdict '" + verdict + "' for task #" + taskId + ".";
      } else {
        verdictStatus.textContent = "Entomatica host bridge is unavailable in standalone preview.";
      }
    });
  }

  if (bridge && typeof bridge.onMessage === "function") {
    bridge.onMessage(renderMessage);
    emit("refresh", {});
  } else {
    verdictStatus.textContent = "Standalone preview mode (no host bridge attached).";
  }
})();
