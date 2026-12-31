from typing import Final

LANDLOCK: Final = r"""
import ctypes
import os
import sys

if os.uname().machine != "x86_64" or ctypes.sizeof(ctypes.c_void_p) != 8:
    raise SystemExit("Claude reviewer confinement requires Linux x86-64")

libc = ctypes.CDLL(None, use_errno=True)

def syscall(number, *arguments):
    result = libc.syscall(number, *arguments)
    if result < 0:
        raise OSError(ctypes.get_errno(), "Landlock syscall failed")
    return result

create_ruleset, add_rule, restrict_self = 444, 445, 446
execute, read_file, read_dir, write_file = 1, 4, 8, 2
readable = execute | read_file | read_dir

class Beneath(ctypes.Structure):
    _pack_ = 1
    _fields_ = [("allowed_access", ctypes.c_uint64), ("parent_fd", ctypes.c_int)]

if syscall(create_ruleset, 0, 0, 1) < 1:
    raise SystemExit("Claude reviewer confinement requires Landlock ABI 1 or later")
handled = ctypes.c_uint64(readable | write_file)
rules = syscall(create_ruleset, ctypes.byref(handled), ctypes.sizeof(handled), 0)
for path in ("/workspace", "/usr", "/etc", "/provider", "/rust", "/cargo", "/home"):
    fd = os.open(path, os.O_PATH | os.O_CLOEXEC | os.O_NOFOLLOW)
    syscall(add_rule, rules, 1, ctypes.byref(Beneath(readable, fd)), 0)
    os.close(fd)
for path in ("/state", "/tmp", "/dev"):
    fd = os.open(path, os.O_PATH | os.O_CLOEXEC | os.O_NOFOLLOW)
    syscall(add_rule, rules, 1, ctypes.byref(Beneath(readable | write_file, fd)), 0)
    os.close(fd)
if libc.prctl(38, 1, 0, 0, 0) != 0:
    raise SystemExit("could not set no_new_privs for Claude reviewer confinement")
syscall(restrict_self, rules, 0)
os.close(rules)
os.closerange(3, os.sysconf("SC_OPEN_MAX"))
os.execve(sys.argv[1], sys.argv[1:], os.environ)
"""
