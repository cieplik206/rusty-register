// Reads JavaScript on stdin and prints the `app.component('v-x', {...})` calls it holds: the
// component's name, the object literal's range and the whole statement's range.
import { parse } from "acorn";

let source = "";
process.stdin.setEncoding("utf8");
for await (const chunk of process.stdin) source += chunk;

const found = [];
let error = null;

try {
    const ast = parse(source, { ecmaVersion: "latest", sourceType: "module", allowAwaitOutsideFunction: true });

    for (const statement of ast.body) {
        if (statement.type !== "ExpressionStatement") continue;
        const call = statement.expression;
        if (call.type !== "CallExpression" || call.callee.type !== "MemberExpression") continue;
        if (call.callee.object.name !== "app" || call.callee.property.name !== "component") continue;
        const [name, definition] = call.arguments;
        if (!name || name.type !== "Literal" || !definition || definition.type !== "ObjectExpression") continue;
        found.push({ name: name.value, start: definition.start, end: definition.end, statementStart: statement.start, statementEnd: statement.end });
    }
} catch (e) {
    error = String(e.message);
}

process.stdout.write(JSON.stringify({ found, error }));
