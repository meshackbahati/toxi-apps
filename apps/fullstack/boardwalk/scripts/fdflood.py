import socket, time
held = []
for _ in range(900):
    try:
        held.append(socket.create_connection(("127.0.0.1", 9755), timeout=2))
    except Exception:
        pass
time.sleep(4)
print("held", len(held), "sockets")
for s in held:
    s.close()
