# File Global Variables
One of the next feature we need to implement is the file level global variables. Basically we want to be able set certain values in the UI and then use them as values in the graph.

# Location
Add a new button to the right side of the file widget

# Panel Button
The panel button can just use "\u{f0169}" as the icon.

# Panel content
Also this panel should contain CRUD operations to create the variables. I was thinking a simple dropdown list with an add button at the top then the list of current variables.

# Variable row.
This should contain a text field for the name of the variable and then a select box to select its type. and a type input for the type selected. Also a delete button would be useful

# Data Model
Simple use SNDData for the value. since thats the type were going to have to insert into the asset file later.

Currently this is not implemented but here is the plan. The SNDFile contains global properties, were going to use this in the future to set the default profile as well as store some other file wide settings. We want to store these variables in this properties map using a string filter. So lets say we want to create a variable of type `string` named `test` and with value `ahh`, we want to store that key with the prefix insert("variable.test", "ahh"). The goal is to put the "variable." prefix on the variable keys that way we can filter them to remove the keys that arent for variables.

We may need to create a resource to temperarily store the variable data but im not sure, i simply no know were not updating the asset just yet. But we may need to add a resource on the graph file entity that actually tracks these variables. so we can update the asset later. This will also give us a better place to read the variables from when updating our nodes.

# Graph Nodes.
I have already created 2 new graph nodes, @src/nodes/variables_input.rs & @src/nodes/variables_output.rs This is to modify the variables as well as use there value within the graph itself. They should automatically update the ports so that there is one port for each variable thus i can use the port to connect to other nodes.

These graph nodes should have there ports automatically updated to reflect witch variables are available. Variable name is port name obviously type and value are the type and value.

# Currently there is no saving the UI acts as the source of truth when editing
Eventuually we will create a system that updates the loaded SNDFile assets and saves them but that is out of scope for now. The ui should never read this file. the application reads it creates the UI then when edit the UI, and to save well read the ui data back into the asset file for saving. So we should be able to get this completely working without saving to file, the graph node ports and everything should be able to work without actually saving anything

# Already Completed
- Added a new button and panel to the file_panel
- Created the graph nodes (VariableInput/VariableOutput)
- Created a widgets modele to store the panel content @src/widgets/variables
- Created a plugin for the Widget @src/widgets/variables/plugin.rs
- Registered the plugin in WidgetsPlugins

# Tasks That need completeing 
- Creating the variables widgets edit widgets.
- Implementing the panel that allows editing the widgets.
- Implementing generating the ports dynamically based on the variable types
