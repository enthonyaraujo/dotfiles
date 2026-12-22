#!/usr/bin/env bash
set -u

# Poll PCI power state without opening the device. Even an idle nvidia-smi
# query can reset the driver's autosuspend timer.
next_query=0
sample_gpu() {
    local gpu status usage
    for gpu in /sys/bus/pci/drivers/nvidia/????:??:??.?; do
        [[ -r $gpu/power/runtime_status ]] || continue
        status=$(<"$gpu/power/runtime_status")
        case "$status" in
            suspended|suspending)
                next_query=0
                printf '%s\n' '{"text":"0%","tooltip":"NVIDIA sleeping","class":"suspended"}'
                return ;;
            active|unsupported) ;;
            *) continue ;;
        esac

        if (( SECONDS < next_query )); then
            return
        fi
        if usage=$(nvidia-smi -i "${gpu##*/}" --query-gpu=utilization.gpu \
                --format=csv,noheader,nounits 2>/dev/null) && [[ $usage =~ ^[0-9]+$ ]]; then
            printf '{"text":"%s%%","tooltip":"NVIDIA usage: %s%%","class":"gpu"}\n' "$usage" "$usage"
            if [[ $usage == 0 ]]; then
                # Leave time for runtime D3 before sampling utilization again.
                next_query=$((SECONDS + 20))
            fi
            return
        fi
        next_query=$((SECONDS + 20))
        break
    done
    printf '%s\n' '{"text":"","class":"unavailable"}'
}

if [[ ${1:-} == --watch ]]; then
    while true; do
        sample_gpu
        sleep 2
    done
else
    sample_gpu
fi
