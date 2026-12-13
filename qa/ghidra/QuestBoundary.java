// Static inspection of one reviewed ELF function, without whole-program analysis.
import ghidra.app.script.GhidraScript;
import ghidra.app.cmd.disassemble.DisassembleCommand;
import ghidra.app.decompiler.DecompInterface;
import ghidra.app.decompiler.DecompileResults;
import ghidra.program.model.address.Address;
import ghidra.program.model.address.AddressSet;
import ghidra.program.model.listing.Function;
import java.nio.file.Files;
import java.nio.file.Path;

public class QuestBoundary extends GhidraScript {
    @Override
    public void run() throws Exception {
        String[] args = getScriptArgs();
        if (args.length != 4) throw new IllegalArgumentException("entry size digest output");
        if (!currentProgram.getExecutableSHA256().equalsIgnoreCase(args[2]))
            throw new IllegalStateException("Artifact digest mismatch");
        Path output = Path.of(args[3]);
        if (Files.exists(output)) throw new IllegalStateException("Output exists");
        Address start = currentProgram.getImageBase().add(Long.parseUnsignedLong(args[0], 16));
        long size = Long.parseLong(args[1]);
        if (size < 1 || size > 32768) throw new IllegalArgumentException("Function budget");
        AddressSet body = new AddressSet(start, start.add(size - 1));
        new DisassembleCommand(start, body, true).applyTo(currentProgram, monitor);
        Function function = getFunctionAt(start);
        if (function == null) function = createFunction(start, "reviewed_quest_boundary");
        if (function == null) throw new IllegalStateException("Function creation failed");
        function.setBody(body);
        DecompInterface decompiler = new DecompInterface();
        try {
            if (!decompiler.openProgram(currentProgram))
                throw new IllegalStateException(decompiler.getLastMessage());
            DecompileResults result = decompiler.decompileFunction(function, 45, monitor);
            if (!result.decompileCompleted() || result.getDecompiledFunction() == null)
                throw new IllegalStateException(result.getErrorMessage());
            Files.writeString(output, "// Provider image base: " + currentProgram.getImageBase()
                + "; selected address: " + start + "\n" + result.getDecompiledFunction().getC());
            println("QUEST_BOUNDARY_EXPORTED " + start);
        } finally {
            decompiler.dispose();
        }
    }
}
