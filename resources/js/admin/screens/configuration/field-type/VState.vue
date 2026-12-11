<!-- `v-state`, ported from resources/views/admin/configuration/field-type.html -->
<script>
import { defineComponent } from 'vue'
import { $core } from '@admin/runtime'

export default defineComponent({
    name: 'VState',
    data() {
        return {
            country: "",

            isStateComponenetLoaded: false,

            countryStates: ($core.groupedStatesByCountries())                };
    },

    created() {
        this.$emitter.on('country-changed', (value) => this.country = value);

        setTimeout(() => {
            this.isStateComponenetLoaded = true;
        }, 0);
    },

    methods: {
        haveStates() {
            /*
            * The double negation operator is used to convert the value to a boolean.
            * It ensures that the final result is a boolean value,
            * true if the array has a length greater than 0, and otherwise false.
            */
            return !!this.countryStates[this.country]?.length;
        },
    },
})
</script>

<template>
    <div>
        <slot
            :country="country"
            :country-states="countryStates"
            :have-states="haveStates"
            :is-state-componenet-loaded="isStateComponenetLoaded"
        >
        </slot>
    </div>
</template>
