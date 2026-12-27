"""Reads tasks with the code of Ansible, and prints the arguments that the shell would get, or null. Runs nothing."""
import json
import sys

from ansible.parsing.dataloader import DataLoader
from ansible.parsing.mod_args import ModuleArgsParser
from ansible.plugins.loader import init_plugin_loader
from ansible.template import Templar

# Without it, Ansible only finds the modules by their short name.
init_plugin_loader()
loader = DataLoader()


def shell_arguments(text):
    task = loader.load(text)
    _, arguments, _ = ModuleArgsParser(task).parse()
    # A template could run programs with a lookup.
    templar = Templar(loader=loader, variables={})
    arguments = templar.template(arguments, disable_lookups=True)
    command = arguments.get("cmd") or arguments.get("_raw_params")
    is_only_command = not arguments.keys() - {"cmd", "_raw_params", "_uses_shell", "executable"}
    if not is_only_command or not isinstance(command, str):
        return None
    shell = "bash" if arguments.get("executable") == "/bin/bash" else "sh"
    return [shell, "-c", str(command)]


for text in sys.stdin.read().split("\0"):
    try:
        print(json.dumps(shell_arguments(text)))
    except Exception:  # Each kind of mistake has its own class, and all mean that it cannot be read.
        print("null")
