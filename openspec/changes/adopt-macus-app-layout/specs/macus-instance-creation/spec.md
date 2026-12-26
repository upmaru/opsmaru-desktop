# Spec Delta

## MODIFIED Requirements

### Requirement: Create from a short form

The page of the project `default` SHALL offer **Create instance**, also when there are no instances. Now SHALL offer it when there are no instances, and Find always when it can be used. Each SHALL open the same form on the page of `default`. The form SHALL ask only for a name, container or virtual machine, and one of the images in the app. It SHALL start with a free name, a container and one image already chosen. It SHALL accept only names that Incus accepts, and say what is wrong with another.

#### Scenario: First instance

- **WHEN** the list is current and empty, and the owner chooses **Create instance** and then **Create and start**
- **THEN** one container with the suggested name is requested from the first image

#### Scenario: Name not allowed

- **WHEN** the owner types a name that has a capital letter, starts with a digit, ends with a hyphen or is taken in the project `default`
- **THEN** the form says why and cannot be sent

#### Scenario: No nested virtualization

- **WHEN** Incus does not report that it can run virtual machines
- **THEN** that choice is disabled with the reason, and containers can be created
