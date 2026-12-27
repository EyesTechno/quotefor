// Reads steps such as sh '...' with the Groovy of Jenkins, and prints the arguments that the shell would get, or null.
// It only takes the syntax tree: nothing of the step is run.
import groovy.json.JsonOutput
import org.codehaus.groovy.ast.builder.AstBuilder
import org.codehaus.groovy.ast.expr.ConstantExpression
import org.codehaus.groovy.control.CompilePhase

def scriptOf(String step) {
    def block = new AstBuilder().buildFromString(CompilePhase.CONVERSION, true, step)[0]
    if (block.statements.size() != 1) {
        return null
    }
    def arguments = block.statements[0].expression.arguments.expressions
    return arguments.size() == 1 && arguments[0].class == ConstantExpression ? arguments[0].value : null
}

System.in.getText('UTF-8').split('\0').each { step ->
    def script = null
    try {
        script = scriptOf(step)
    } catch (Exception | Error ignored) {
        // Groovy does not accept it.
    }
    def shell = script?.startsWith('#!') ? 'bash' : 'sh'
    println(script == null ? 'null' : JsonOutput.toJson([shell, '-c', script]))
}
