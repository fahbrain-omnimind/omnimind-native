# ALSA / interface bug — diagnóstico (2026-12-10)

Sintoma relatado: após respostas, erros ALSA do tipo `lib pcm ... cannot get
card index 0` (possível `cannot open slave`), no cliente/TUI.

## O que foi checado neste VM

- `ls /dev/snd`: ausente (sem cartão/dispositivo de som).
- Não há `pipewire`/`pulseaudio` nem processo de áudio.
- Nenhum log do próprio VM contém a mensagem ALSA (journal/dmesg/aplicação).
- O servidor Erika (`:8081`), o Erika 27B (`:8098`), o `llama-server`
  (`:18098`) e o daemon não abrem áudio; não há código ALSA neles.
- `scripts/audit_erika_runtime.sh`: 15 OK / 1 WARN / 0 FAIL; o WARN é
  `ALSA/sound: sem /dev/snd (headless esperado)`.

## Interpretação

A mensagem vem de um processo cliente/TUI/plug-in tentando abrir o dispositivo
ALSA padrão num ambiente sem cartão de som. O servidor/LLM não é a fonte. Pode
ser o cliente OpenCode/TUI, um plug-in de notificação/áudio, ou um launcher;
não é o backend Erika. Em container/VM headless, `/dev/snd` ausente é esperado.

## O que não foi possível

- Reproduzir o erro neste VM headless (sem cliente/áudio).
- Capturar o stderr/log do cliente; sem isso não dá para identificar o processo
  nem o backend exato. A correção depende desse contexto, não do kernel/servidor.

## Mitigações imediatas (cliente/TUI)

- Desative som/notificações/áudio no cliente ou no plug-in responsável.
- Se o cliente aceitar backend de áudio, use dummy/null (ex.:
  `SDL_AUDIODRIVER=dummy` para apps SDL; para PulseAudio/PipeWire em headless,
  aponte para um null sink ou desative o servidor; para ALSO, use um dispositivo
  null/plughw se existir — neste VM não existe).
- Em container com áudio real, passe `--device /dev/snd` e o grupo correto;
  em headless, prefira desligar áudio.
- Se o erro vier de um launcher específico, consulte a doc do launcher; não
  instale drivers/cartões no VM sem necessidade.

## O que enviar para diagnosticar de verdade

1. Cliente/comando e versão (ex.: `opencode --version`) e o trecho completo do
   stderr/log com a linha ALSA e as linhas anteriores.
2. `ps`/`pstree` no momento do erro (ou log de processos) e `env` relevante do
   cliente (`DISPLAY`, `WAYLAND_DISPLAY`, `PULSE_SERVER`, `ALSA_CONFIG_PATH`,
   backend de áudio).
3. Se possível, rodar com áudio desativado/debug para ver se o erro desaparece.

Com isso dá para saber se é cliente, plug-in, container ou configuração. Aqui
fica documentado como "cliente/TUI/headless, não reproduzido no servidor". Não
é uma correção final; o estado do servidor/VM é limpo (0 FAIL, só WARN
headless). Ver `docs/STATUS_2026-12-10.md` e o runtime audit.