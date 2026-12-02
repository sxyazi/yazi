# nu-lint-ignore: unused_helper_functions
def "nu-complete ya" [place: record<command: list<string>>]: nothing -> list<record<value: string, description: string>> {
	^ya cmp powershell -- ...$place.command | lines | split column (char tab) value description
}
@complete 'nu-complete ya'
export extern ya []
