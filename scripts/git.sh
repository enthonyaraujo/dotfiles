#!/usr/bin/env bash
set -euo pipefail

if (( EUID == 0 )); then
    echo "Run this script as your regular user, without sudo." >&2
    exit 1
fi

for cmd in git ssh ssh-keygen ssh-add; do
    if ! command -v "$cmd" >/dev/null 2>&1; then
        echo "Missing required command: $cmd" >&2
        exit 1
    fi
done

echo "===== Configuring Git ====="

read -rp "Enter your name for Git: " GIT_NAME
while [[ -z "$GIT_NAME" ]]; do
    read -rp "Name cannot be empty. Please enter again: " GIT_NAME
done

read -rp "Enter your email for Git/GitHub: " GIT_EMAIL
while [[ -z "$GIT_EMAIL" ]]; do
    read -rp "Email cannot be empty. Please enter again: " GIT_EMAIL
done

git config --global user.name "$GIT_NAME"
git config --global user.email "$GIT_EMAIL"
git config --global init.defaultBranch main

echo
echo "Git configured:"
printf 'user.name: %s\n' "$(git config --global --get user.name)"
printf 'user.email: %s\n' "$(git config --global --get user.email)"
printf 'init.defaultBranch: %s\n' "$(git config --global --get init.defaultBranch)"

echo
echo "===== Configuring SSH ====="

umask 077
mkdir -p "$HOME/.ssh"
chmod 700 "$HOME/.ssh"

KEY_PATH="$HOME/.ssh/id_ed25519"

if [[ ! -f "$KEY_PATH" ]]; then
    if [[ -e "$KEY_PATH" || -L "$KEY_PATH" || -e "$KEY_PATH.pub" || -L "$KEY_PATH.pub" ]]; then
        echo "An incomplete or unexpected key pair exists. Inspect it before continuing." >&2
        exit 1
    fi
    echo "Generating SSH key..."
    ssh-keygen -t ed25519 -C "$GIT_EMAIL" -f "$KEY_PATH"
else
    echo "SSH key already exists at: $KEY_PATH"
fi

chmod 600 "$KEY_PATH"

if [[ ! -f "$KEY_PATH.pub" ]]; then
    if [[ -e "$KEY_PATH.pub" || -L "$KEY_PATH.pub" ]]; then
        echo "Unexpected public key path: $KEY_PATH.pub" >&2
        exit 1
    fi
    echo "Recovering the public key from the private key..."
    PUBLIC_KEY="$(ssh-keygen -y -f "$KEY_PATH")"
    printf '%s\n' "$PUBLIC_KEY" > "$KEY_PATH.pub"
fi
chmod 644 "$KEY_PATH.pub"

echo
echo "Checking for an existing SSH agent..."
AGENT_STATUS=0
ssh-add -l >/dev/null 2>&1 || AGENT_STATUS=$?

if (( AGENT_STATUS == 0 || AGENT_STATUS == 1 )); then
    if ! ssh-add "$KEY_PATH"; then
        echo "Warning: unable to add the key to the agent; testing the key directly." >&2
    fi
else
    echo "No usable SSH agent found. SSH can still use the key directly."
    echo "To cache the passphrase, start an agent in your own terminal and add the key."
fi

echo
echo "COPY THE PUBLIC KEY BELOW AND ADD IT TO GITHUB IF NOT ALREADY REGISTERED:"
echo "https://github.com/settings/keys"
echo "----------------------------------------"
cat "$KEY_PATH.pub"
echo "----------------------------------------"

read -rp "Enter 'y' after adding or confirming the key on GitHub: " OK
if [[ "${OK,,}" != "y" ]]; then
    echo "SSH verification cancelled. Git settings and key files were kept."
    exit 1
fi

echo
echo "Testing connection to GitHub..."
echo "If prompted to trust GitHub for the first time, verify its host fingerprint:"
echo "https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/githubs-ssh-key-fingerprints"

SSH_STATUS=0
SSH_OUTPUT="$(LC_ALL=C ssh -T -o IdentitiesOnly=yes -i "$KEY_PATH" git@github.com 2>&1)" || SSH_STATUS=$?
printf '%s\n' "$SSH_OUTPUT"

# GitHub intentionally returns status 1 after a successful SSH authentication.
if [[ "$SSH_STATUS" -eq 1 && "$SSH_OUTPUT" == *"You've successfully authenticated"* ]]; then
    echo "Configuration complete. Verify the GitHub username shown above."
else
    echo "SSH authentication could not be verified (exit status: $SSH_STATUS)." >&2
    exit 1
fi
