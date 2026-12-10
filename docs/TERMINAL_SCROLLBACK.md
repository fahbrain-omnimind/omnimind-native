# Terminal: scrollback/history e uso no VM headless

Objetivo: não perder saída anterior e ter histórico navegável quando o
cliente/TUI não oferece scrollback confiável. O ambiente é headless
(`DISPLAY` unset), então o que vale é o terminal dentro do VM/captura de log.

## Configuração existente

- **tmux 3.4** — `/root/.tmux.conf`: `history-limit 100000`, mouse,
  `mode-keys vi`, base index ajustado. Usar:
  - `tmux new -s work` / `tmux attach -t work`
  - rolo: `Ctrl-b [` (vi/vi keys), `q` para sair; ou `Ctrl-b PageUp/PageDown`
    com mouse ativo.
  - capturar: `tmux capture-pane -p -S -2000` (últimas 2000 linhas) ou
    `tmux capture-pane -p -S -` (desde o início do histórico).
  - salvar: `tmux capture-pane -p -S - > /tmp/opencode/capture.txt`
- **screen 4.09** — `/root/.screenrc`: `defscrollback 10000`. Usar:
  - `screen -S work` / `screen -r work`
  - rolo: `Ctrl-a [` entra no copy mode (setas/PageUp/PageDown; `q`/`Esc`
    sai). `Ctrl-a ]` cola, não rola.
  - capturar: `screen -X hardcopy -h /tmp/opencode/screen.txt` (com `-h`
    inclui o scrollback)
- **less 590** — para paginar/logs: `less +G file`, `G` (fim), `g` (início),
  `/pattern`, `n`/`N`, `F` (follow), `q`. Use `LESS='-R'` para cores/escapes.
- **Histórico de shell** — `HISTSIZE`/`HISTFILESIZE` grandes (ex.:
  100000) e timestamps se o shell suportar; `history | tail`, `Ctrl-r`
  (reverse search). Em zsh/fish, equivalents (`HISTFILE`, `history`).
- **Logs** — prefira `cmd 2>&1 | tee /tmp/opencode/run.log` ou
  `script -q -c 'cmd' /tmp/opencode/session.log` para preservar stdout/stderr
  e timings; `journalctl`/`docker logs` quando o processo for serviço.

## Limitação / cliente real

A configuração garante scrollback/histórico no terminal dentro do VM (tmux/
screen/less). O cliente OpenCode/TUI pode ter seu próprio scrollback e
comportamento; esse não foi confirmado aqui (headless, sem cliente interativo).
Se o cliente perder scrollback, use uma sessão tmux/screen externa, capture
com `capture-pane`/`hardcopy`, ou redirecione a saída do cliente para um log.
Para o bug ALSA, ver `docs/ALSA_INTERFACE_DIAGNOSIS.md`: o erro é provável
cliente/TUI/plug-in, não reproduzido neste VM.