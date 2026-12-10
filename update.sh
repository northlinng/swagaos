#!/bin/sh
# Обновление TuffOS: тот же установщик, только без запуска после установки.
set -eu
curl -fsSL https://raw.githubusercontent.com/northlinng/tuffos/main/install.sh | TUFFOS_NO_RUN=1 sh
echo "TuffOS updated successfully."
echo "Restart TuffOS to use the new version."
