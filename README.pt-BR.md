# Central de Performance Preceptor (`preceptor-perf-center`)

> **Interface desktop migrada.** A janela PyQt6 `preceptor-performance-center` passou para o [Painel Preceptor](https://github.com/preceptor-os/preceptor-panel). Este repositório continua sendo o motor de scan, plano e apply de desempenho.

[![Repositório](https://img.shields.io/badge/Preceptor_OS-Motor_de_Performance-D11F2C?style=for-the-badge)](https://github.com/preceptor-os/preceptor-perf-center)
[![Núcleo](https://img.shields.io/badge/Nucleo-Rust_Somente_Leitura-171A20?style=for-the-badge&logo=rust&logoColor=white)](./src)
[![Desktop](https://img.shields.io/badge/KDE_Plasma_6-Obsidian_Crimson-D11F2C?style=for-the-badge)](#central-desktop-preceptor-performance-center)
[![Licença: MIT](https://img.shields.io/badge/Licenca-MIT-282C35?style=for-the-badge)](./LICENSE)

Auditoria nativa de performance em Linux, plano somente leitura e apply assistido por Polkit de um perfil allowlisted. O motor é um binário standalone para hosts Arch Linux, CachyOS e Preceptor OS com KDE Plasma 6.

Documentação em inglês: [README.md](./README.md).

Este repositório é a fonte canônica de:

- **`preceptor-perf-center`**: motor Rust sem privilégio para scan, plan e status (`schema_version` `1.0.0`).
- **`preceptor-performance-center`**: aplicação desktop nativa PyQt6 com a identidade Preceptor Obsidian/Crimson.
- **`packaging/preceptor-perf-apply`**: helper Polkit de injeção zero em `/usr/local/libexec/preceptor-perf-apply`.

Versão atual da crate: `0.1.0`. Repositório canônico: [https://github.com/preceptor-os/preceptor-perf-center](https://github.com/preceptor-os/preceptor-perf-center).

---

## Arquitetura e invariantes

`preceptor-perf-center` separa o núcleo Rust somente leitura do helper privilegiado.

1. **Scan, plan e status somente leitura.** Esses verbos leem `/proc`, `/sys` e `/etc`. Não chamam `pkexec` e não escrevem `/etc`, `/boot`, sysfs, sysctl, fstab ou GRUB.
2. **Apply Polkit depois de `--confirm`.** `apply` e `revert` sem `--confirm` imprimem erro, saem com `64` e não iniciam `pkexec`. Depois da confirmação o motor executa exatamente `["/usr/bin/pkexec", "/usr/local/libexec/preceptor-perf-apply", "apply"|"revert"]`.
3. **Zero Electron, zero TCP, zero daemon root.** A CLI e a janela desktop rodam sob demanda. Nenhum processo abre porta de escuta. Não há serviço root residente.
4. **Confiança do helper falha fechada.** O helper precisa ser arquivo regular, dono `root:root`, modo `0755`, sem symlink e sem escrita de grupo ou outros. Argumentos extras no helper saem com `64`.
5. **O scan é mais largo que o apply.** Quinze checks rodam em todo `scan`. O helper grava só a allowlist abaixo. Flash de BIOS, troca de banda Wi-Fi, mudança de governor da CPU, desligar serviços ociosos, controle de ventoinha, reboot e `mitigations=off` ficam fora do helper.

A janela desktop nunca executa `pkexec`. Ela executa o motor Rust com uma lista de argv.

---

## O que o scan detecta

`scan` sempre emite estes 15 check ids, nesta ordem. Cada finding tem `status` `PASS`, `WARN` ou `FAIL`.

| Check id | O que lê | Apply na v1 |
| :--- | :--- | :--- |
| `perf_profile` | Chassis DMI. Chassis de laptop `{8,9,10,11,14,30,31,32}` resolvem para laptop (alvo `vm.swappiness` `60`). Os demais resolvem para workstation (alvo `10`). `--profile auto\|laptop\|workstation`. | Só identidade |
| `perf_ram_zram` | Presença de zram, used/size do zram, `MemAvailable`/`MemTotal`, pressão de swap | Consultivo |
| `perf_tmp_mount` | `/tmp` em `/proc/mounts`: tmpfs com `nosuid` e `nodev`. Uso `>= 80%` é `WARN`. `/tmp` ausente é `FAIL`. | Elegível |
| `perf_thp` | Transparent hugepages. O token alvo é `[madvise]`. O helper nunca recomenda `always`. | Elegível |
| `perf_swappiness` | `vm.swappiness` ao vivo contra o alvo do perfil resolvido | Elegível |
| `perf_power` | sysfs de AC e `powerprofilesctl`. Em AC o perfil alvo é `performance`. | Elegível |
| `perf_cpu_governor` | `scaling_governor` de `cpu0`. Em AC, se o perfil de energia é `performance` e o governor é `powersave`, o finding é `WARN`. | Consultivo |
| `perf_nvidia_pci` | Vendor PCI `10de` em `/sys/bus/pci/devices/*/vendor`, mais tokens `nvidia_drm.*` em `/etc/default/grub`. A presença nunca vem de `nvidia-smi`. | Elegível |
| `perf_tmp_caches` | `TMPDIR`, `CARGO_TARGET_DIR` e `TRIVY_CACHE_DIR` resolvendo sob `/tmp` | Elegível |
| `perf_wifi_band` | Frequência associada. `< 3000 MHz` (2,4 GHz) é `WARN`. `>= 5000 MHz` é `PASS`. Associação ilegível é `WARN`. | Consultivo |
| `perf_idle_services` | Unidades allowlisted enabled e active: `bluetooth.service`, `cups.service`, `cups-browsed.service`, `avahi-daemon.service`, mais `ModemManager.service` quando não há dispositivo WWAN | Consultivo |
| `perf_sysctl_conflicts` | `/etc/sysctl.d/*.conf` em ordem lexicográfica. A mesma chave com dois ou mais valores distintos é `WARN`. O último arquivo vence. | Elegível (só o drop-in `zz`) |
| `perf_bios_age` | Data de BIOS no DMI (`YYYY-MM-DD` ou `MM/DD/YYYY`). Idade acima de 24 meses é `WARN`. Idade nunca vira `FAIL`. | Consultivo |
| `perf_thermal` | Prefere `thermal_zone*` do tipo `x86_pkg_temp`. `PASS` abaixo de 85 C, `WARN` de 85 C a 94,999 C, `FAIL` a partir de 95 C. Ventoinhas paradas com `>= 85 C` sobem um nível. | Consultivo |
| `perf_helper` | Helper presente e confiável. Helper ausente é `WARN`. Helper presente e não confiável é `FAIL`. | Pré-condição |

`status` emite um recorte compacto: `perf_profile`, `perf_swappiness`, `perf_sysctl_conflicts`, `perf_nvidia_pci`, `perf_thp`, `perf_power`, `perf_tmp_mount`, `perf_helper`.

`WARN` típicos em laptop incluem governor `powersave` com perfil de energia `performance` em AC, Wi-Fi associado em 2,4 GHz, unidades ociosas de Bluetooth ou Avahi, drop-ins sysctl conflitantes, firmware de BIOS datado de 2024 e caches de compilação com `CARGO_TARGET_DIR` apontando para `/tmp`. Esses findings permanecem no relatório. O apply só os altera quando o check está na allowlist do helper.

As strings `recommendation` do JSON estão em inglês. A janela desktop troca os próprios rótulos entre inglês e português.

`gate_status` é `BLOQUEADO` quando algum finding é `FAIL` ou `CRITICAL`, `ATENCAO` quando algum finding é `WARN`, senão `LIMPO`. Um `scan` bem-sucedido ainda sai com `0` quando há `WARN` ou `FAIL`, salvo se `--fail-on` casar.

---

## Allowlist de apply e limites consultivos

O apply assistido existe e é estreito. Depois da autenticação Polkit o helper pode gravar:

- `/etc/sysctl.d/zz-preceptor-perf.conf` (somente `vm.swappiness`)
- `/etc/tmpfiles.d/preceptor-perf-thp.conf` (`madvise`)
- `/etc/systemd/system/preceptor-perf.service` (AC `powerprofilesctl set performance`)
- tokens NVIDIA em `/etc/default/grub` com base no PCI `10de`, depois `grub-mkconfig` quando presente
- `/etc/fstab` `/tmp` `nosuid,nodev` quando já existe linha tmpfs
- `$HOME/.config/environment.d/100-preceptor-perf.conf` para os caches do `PKEXEC_UID` ficarem fora de `/tmp`

O helper também remonta `/tmp` quando montado, aplica o drop-in zz de sysctl, grava THP `madvise` e habilita a unidade oneshot. Os backups ficam em `/var/lib/preceptor/perf-backup` (`0700`). `revert --confirm` restaura as entradas do MANIFEST nessa allowlist.

O helper não altera BIOS, banda Wi-Fi, governor da CPU, serviços ociosos nem ventoinhas. Esses checks permanecem `apply_eligible=false`. O `plan` lista-os em `manual_only` quando não estão `PASS`.

`apply` recusa `--profile` que discorde do chassis detectado e recusa executar contra uma raiz de fixture.

---

## Instalação

### Pré-requisitos (Arch Linux / CachyOS / Preceptor OS)

```bash
sudo pacman -S --needed python-pyqt6 polkit
```

`power-profiles-daemon` é necessário para um finding `perf_power` legível. Builds a partir do fonte precisam de Rust stable e Cargo.

### Compilar e instalar a partir do fonte

```bash
git clone https://github.com/preceptor-os/preceptor-perf-center.git
cd preceptor-perf-center

RUSTFLAGS="-C link-arg=-Wl,-z,relro,-z,now -C link-arg=-Wl,-z,noexecstack" \
  cargo build --release --locked

cargo test --locked
./target/release/preceptor-perf-center --self-test

# Instalação de sistema: motor, central desktop, helper Polkit e policy
./install.sh

# Instalação só do usuário em ~/.local (sem sudo). Apply e revert falham
# fechados até uma instalação de sistema gravar o helper como root:root 0755.
./install.sh --user
```

`install.sh` compila o binário release endurecido quando `target/release/preceptor-perf-center` e `bin/preceptor-perf-center` estão ambos ausentes. Sempre executa `--self-test` antes de copiar arquivos. A instalação de sistema grava o helper como `root:root` `0755` e recusa dono `nobody`.

O workflow de GitHub Release (`.github/workflows/release.yml`) empacota `preceptor-perf-center-<tag>-linux-x86_64.tar.gz` e `SHA256SUMS.txt` quando uma tag `v*.*.*` é publicada.

### Desinstalar

```bash
./install.sh --uninstall
```

---

## Central desktop (`preceptor-performance-center`)

A janela PyQt6 está em [`ui/preceptor-performance-center`](./ui/preceptor-performance-center). Usa a mesma identidade Obsidian/Crimson da Central de Segurança: fundo `#171A20`, cards `#11141B`, hairline `#2B3242` e acentos Crimson `#D11F2C` / `#E02432` / `#C82330`. Quando o painel unificado existir, ele é `preceptor-panel` (alvo público: [https://github.com/preceptor-os/preceptor-panel](https://github.com/preceptor-os/preceptor-panel)).

- Abas: KPIs da visão geral, Achados, Plano, Apply / Revert, JSON bruto.
- O locale padrão é inglês. O botão de locale troca a janela para português.
- Ordem de busca do motor: `PRECEPTOR_PERF_ENGINE`, `target/release` ou `bin` irmãos, `/usr/bin`, `/usr/local/bin`, `~/.local/bin`, depois `PATH`.
- O JSON só é aceito quando `schema_version` é `1.0.0`.
- Apply e revert abrem um diálogo de confirmação e então executam `apply --confirm` ou `revert --confirm` no motor.

Depois da instalação:

```bash
preceptor-performance-center
```

---

## Referência da CLI

Se nenhum verbo for passado, o binário executa `scan`.

```bash
# Scan somente leitura dos 15 checks canônicos
preceptor-perf-center scan

# JSON legível por máquina (schema 1.0.0)
preceptor-perf-center scan --json

# Fixar o perfil num scan pontual
preceptor-perf-center scan --profile laptop

# Gate de CI: sai com 2 quando um token listado casa
preceptor-perf-center scan --fail-on fail,warn

# Plano somente leitura de apply/revert
preceptor-perf-center plan [--json]

# Postura compacta somente leitura (8 checks)
preceptor-perf-center status [--json]

# Apply assistido via Polkit. --confirm é obrigatório.
preceptor-perf-center apply --confirm [--json]

# Restaura entradas do MANIFEST do helper. --confirm é obrigatório.
preceptor-perf-center revert --confirm [--json]

# Self-test offline: matriz de perfil, PCI, tokens GRUB, argv do helper, schema, fixture templar
preceptor-perf-center --self-test
```

`--fail-on` aceita tokens separados por vírgula: `fail`, `warn`, `critical`, `high`, `medium`, `low`. A comparação ignora maiúsculas.

Com `--json`, o stdout contém só o objeto JSON. A saída humana é o padrão.

### Códigos de saída

| Código | Significado |
| :--- | :--- |
| `0` | Comando concluído e `--fail-on` não casou |
| `2` | `--fail-on` casou, ou helper/`pkexec` falhou depois do confirm |
| `64` | Erro de uso: verbo ou flag desconhecida, `--confirm` ausente, argumentos extras no helper |
| `66` | Helper recusou a mutação pedida |
| `1` | Erro interno inesperado, ou `--self-test` falhou |

### Layout de empacotamento

| Caminho | Destino | Função |
| :--- | :--- | :--- |
| `target/release/preceptor-perf-center` | `/usr/bin/preceptor-perf-center` | Motor Rust sem privilégio |
| `ui/preceptor-performance-center` | `/usr/local/bin/preceptor-performance-center` | Central desktop PyQt6 nativa |
| `packaging/preceptor-perf-apply` | `/usr/local/libexec/preceptor-perf-apply` | Helper Polkit apply/revert de argumento único |
| `packaging/org.preceptor.perf.policy` | `/usr/share/polkit-1/actions/org.preceptor.perf.policy` | Ação Polkit `org.preceptor.perf.apply` |
| `packaging/preceptor-performance-center.desktop` | `/usr/share/applications/` | Lançador desktop |

A instalação `--user` copia motor, UI e entrada desktop para `~/.local` e omite o helper Polkit e a policy.

---

## Gancho futuro no OS

Este produto é um binário standalone. Um gancho posterior do Preceptor OS pode fazer `exec` de `preceptor-perf-center` ou continuar chamando `/usr/local/libexec/preceptor-perf-apply`. Esse gancho fica fora desta crate. O Preceptor OS `1.6.0` (`/usr/bin/preceptor`) não é modificado aqui.

O CI do GitHub Actions está em [`.github/workflows/ci.yml`](./.github/workflows/ci.yml): higiene whitebox, `cargo audit`, `cargo test --locked` real, build release endurecido, `--self-test`, argv do helper `64`, RELRO/`BIND_NOW` e checagem de zero TCP durante `--self-test`.

---

## Licença

Licenciado sob a [Licença MIT](./LICENSE). Parte do ecossistema [Preceptor OS](https://preceptor.eriktonon.com) ([organização GitHub](https://github.com/preceptor-os)).
