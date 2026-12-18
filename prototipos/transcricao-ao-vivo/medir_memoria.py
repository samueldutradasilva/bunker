# PROTÓTIPO: roda a bancada e mostra o pico de memória (RSS) do processo filho
import resource, subprocess, sys, os
saida = sys.argv[1]
with open(saida, "w") as f:
    subprocess.run(sys.argv[2:], stdout=f, stderr=subprocess.DEVNULL, env=os.environ)
print(f"{saida}: pico de memória {resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss/1024:.0f} MB")
