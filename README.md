# PlumaISO v1.0

Editor executivo para ISOs do Windows 11 em Rust, projetado para trabalhar **somente leitura** na ISO original e gerar uma nova ISO bootável (BIOS + UEFI) com modificações em 1 clique.

## Recursos

- **Leitura segura (somente leitura):** lê edições/índices do `install.wim` / `install.esd` sem nunca modificar a ISO original.
- **Montagem e desmontagem limpa:** ao concluir ou fechar o programa, desmonta imagens ISO/WIM e não deixa arquivos em uso.
- **Pasta de trabalho e saída configuráveis:** escolha livremente onde extrair temporariamente e onde salvar a nova ISO.
- **Modificações em 1 clique (Ativar / Desativar / Desinstalar):**
  - Escolha da edição alvo (ex.: manter apenas **Windows 11 Pro**).
  - OOBE automatizado (`autounattend.xml`) com conta local e sem exigir conta Microsoft.
  - Remoção de aplicativos pré-instalados e políticas de desativação para itens protegidos (`Backup do Windows`, `Introdução`).
  - Recursos do Windows (`.NET Framework 3.5` offline via `sxs`, `SMB 1.0/CIFS`, desativação do Internet Explorer).
  - Desativação segura de serviços opcionais (`SysMain`, `DiagTrack`, `WerSvc`, `Fax`, `TrkWks`, `DPS`, `PhoneSvc`, etc.) preservando **Riot Vanguard** (Secure Boot, TPM 2.0, VBS, HVCI, IOMMU e Windows Defender intactos).
  - Pasta `$OEM$` e script `Instalar.ps1` no primeiro login visível com instaladores silenciosos, ajustes de interface, compartilhamento avançado e limpeza automática antes de reiniciar.

## Requisitos no Windows

- Windows 10/11 x64
- Windows ADK (`oscdimg.exe`) para gerar a nova ISO bootável
- Execução como Administrador para operações de imagem (`DISM`) quando aplicáveis

## Compilação

```powershell
cargo build --release
```
