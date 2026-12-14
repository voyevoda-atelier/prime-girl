// Crée au besoin une fonction à chaque adresse donnée puis la décompile.
// Arguments : fichier de sortie, puis adresses en hexadécimal.
import ghidra.app.script.GhidraScript;
import ghidra.app.decompiler.*;
import ghidra.app.cmd.disassemble.DisassembleCommand;
import ghidra.app.cmd.function.CreateFunctionCmd;
import ghidra.program.model.address.*;
import ghidra.program.model.listing.*;
import java.io.*;

public class DecompAt extends GhidraScript {
    @Override
    public void run() throws Exception {
        String[] a = getScriptArgs();
        DecompInterface di = new DecompInterface();
        di.openProgram(currentProgram);
        try (PrintWriter w = new PrintWriter(new FileWriter(a[0]))) {
            for (int i = 1; i < a.length; i++) {
                Address ad = toAddr(Long.parseLong(a[i], 16));
                Function f = getFunctionAt(ad);
                if (f == null) {
                    new DisassembleCommand(ad, null, true).applyTo(currentProgram, monitor);
                    new CreateFunctionCmd(ad).applyTo(currentProgram, monitor);
                    f = getFunctionAt(ad);
                }
                w.println("// ==== " + (f == null ? "?" : f.getName()) + " @ " + ad);
                if (f == null) { w.println("// pas de fonction"); continue; }
                DecompileResults r = di.decompileFunction(f, 120, monitor);
                if (r != null && r.decompileCompleted()) w.println(r.getDecompiledFunction().getC());
                else w.println("// échec");
            }
        }
    }
}
